//! The sampled noise oscillator on Edges' fourth voice.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const INCREMENTS: &[u8; 97 * 2] = include_bytes!("tables/increments.u16le");
const GALOIS: u32 = 4;
const NES_LONG: u32 = 5;

/// The digital oscillator measures pitch in 128ths of a semitone. Its table
/// spans one octave, with an entry every 16 pitch units and a guard entry.
fn phase_increment(hz: f32) -> u32 {
    let note = ((69. + 12. * (hz.clamp(8., 12_000.) / 440.).log2()) * 128.).round() as i32;
    let relative = note - 116 * 128;
    let octave = 12 * 128;
    let shifts = -relative.div_euclid(octave);
    let pitch = relative.rem_euclid(octave) as usize;
    let index = pitch >> 4;
    let read = |i: usize| {
        u32::from(u16::from_le_bytes([
            INCREMENTS[2 * i],
            INCREMENTS[2 * i + 1],
        ]))
    };
    let a = read(index);
    let interpolated = a + (((read(index + 1) - a) * (pitch & 15) as u32) >> 4);
    (interpolated << 8) >> shifts
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Noise {
    clock: f64,
    phase: u32,
    register: u16,
    sample: u16,
}

impl Noise {
    fn tick(&mut self, increment: u32, wave: u32) {
        self.phase = (self.phase + increment) & 0x00ff_ffff;
        // Edges compares only the upper 16 bits of the wrapped 24-bit phase.
        if self.phase >> 8 >= increment >> 8 {
            return;
        }

        if wave == GALOIS {
            self.register = (self.register >> 1) ^ (0u16.wrapping_sub(self.register & 1) & 0xb400);
            self.sample = 512 + (((self.register & 0x0fff) * 3) >> 2);
        } else {
            let tap = if wave == NES_LONG { 1 } else { 6 };
            let bit = (self.register ^ (self.register >> tap)) & 1;
            self.register = (self.register >> 1) | (bit << 14);
            self.sample = if bit != 0 { 0x0300 } else { 0x0cff };
        }
    }
}

impl Unit for Noise {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.register = 1;
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let wave = ctx.ins.control(1) as u32;
        let output = ctx.outs.audio(0);
        if wave < GALOIS {
            output.fill(0.);
            return DoneAction::Nothing;
        }
        let increment = phase_increment(ctx.ins.control(0));
        // Count the 32 MHz timer cycles directly. This also keeps the sample
        // boundaries exact at integer host rates that do not divide its clock.
        let native_tick = 666. * ctx.audio.sample_rate.max(1.);
        for sample in output {
            self.clock += 32_000_000.;
            while self.clock >= native_tick {
                self.clock -= native_tick;
                self.tick(increment, wave);
            }
            *sample = (f32::from(self.sample) - 2048.) / 2048.;
        }
        DoneAction::Nothing
    }
}
