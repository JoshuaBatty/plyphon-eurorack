//! The 24-bit digital oscillator on Edges' fourth voice.

pub(crate) mod timers;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const INCREMENTS: &[u8; 97 * 2] = include_bytes!("tables/increments.u16le");
const TRIANGLES: &[u8; 13 * 513] = include_bytes!("tables/triangles.u8");
const HOLD: &[u8; 128 * 2] = include_bytes!("tables/hold.u16le");
const GALOIS: u32 = 4;
const NES_LONG: u32 = 5;
const TRIANGLE: u32 = 7;
const NES_TRIANGLE: u32 = 8;
const SINE: u32 = 9;

enum Waveform {
    Noise(u32),
    Triangle {
        lower: usize,
        upper: usize,
        balance: u16,
    },
    Sine {
        hold_increment: u16,
    },
}

impl Waveform {
    fn select(wave: u32, pitch: i32, crush: f32) -> Self {
        match wave {
            TRIANGLE | NES_TRIANGLE => {
                // Each pair of tables covers sixteen semitones above MIDI note 12.
                let note = ((pitch >> 7) - 12).max(0) as usize;
                let table = |zone: usize| {
                    if zone >= 6 {
                        6
                    } else if wave == NES_TRIANGLE {
                        7 + zone
                    } else {
                        zone
                    }
                };
                Self::Triangle {
                    lower: table(note >> 4),
                    upper: table((note >> 4) + 1),
                    balance: ((note & 15) << 4) as u16,
                }
            }
            SINE => {
                let code = (crush.clamp(0., 1.) * 255.).round() as usize;
                let i = 2 * code.saturating_sub(128);
                Self::Sine {
                    hold_increment: u16::from_le_bytes([HOLD[i], HOLD[i + 1]]),
                }
            }
            _ => Self::Noise(wave),
        }
    }
}

// The AVR uses nine phase bits for the address and seven for the blend.
// Its two weights add to 255, so preserve the small loss at each stage.
fn interpolate(table: usize, phase: u16) -> u16 {
    let i = table * 513 + (usize::from(phase) >> 7);
    let mix = (phase << 1) & 255;
    u16::from(TRIANGLES[i]) * (255 - mix) + u16::from(TRIANGLES[i + 1]) * mix
}

/// The digital oscillator measures pitch in 128ths of a semitone. Its table
/// spans one octave, with an entry every 16 pitch units and a guard entry.
fn phase_increment(pitch: i32) -> u32 {
    let read = |i: usize| {
        u32::from(u16::from_le_bytes([
            INCREMENTS[2 * i],
            INCREMENTS[2 * i + 1],
        ]))
    };
    let (interpolated, shifts) = crate::dsp::octave_increment(pitch, 116, read);
    (interpolated << 8) >> shifts
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct DigitalOscillator {
    clock: f64,
    phase: u32,
    dac: u32,
    register: u16,
    sample: u16,
    hold_phase: u16,
    _padding: u16,
}

impl DigitalOscillator {
    fn tick(&mut self, increment: u32, wave: &Waveform) {
        self.phase = (self.phase + increment) & 0x00ff_ffff;
        let phase = (self.phase >> 8) as u16;
        let code = match *wave {
            Waveform::Noise(wave) => {
                self.noise(increment, wave);
                self.sample & 0x0fff
            }
            Waveform::Triangle {
                lower,
                upper,
                balance,
            } => {
                let a = interpolate(lower, phase) >> 8;
                let b = interpolate(upper, phase) >> 8;
                (a * (255 - balance) + b * balance) >> 4
            }
            Waveform::Sine { hold_increment } => {
                self.hold_phase = self.hold_phase.wrapping_add(hold_increment);
                if self.hold_phase < hold_increment || hold_increment == 0 {
                    self.sample = interpolate(6, phase);
                }
                self.sample >> 4
            }
        };
        self.dac = u32::from(code);
    }

    fn noise(&mut self, increment: u32, wave: u32) {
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

impl Unit for DigitalOscillator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.register = 1;
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let last = if ctx.ins.len() == 2 { 6 } else { SINE };
        let wave = (ctx.ins.control(1) as u32).min(last);
        let crush = if wave == SINE { ctx.ins.control(2) } else { 0. };
        if wave < GALOIS {
            ctx.outs.audio(0).fill(0.);
            return DoneAction::Nothing;
        }
        let hz = ctx.ins.control(0).clamp(8., 12_000.);
        let pitch = ((69. + 12. * (hz / 440.).log2()) * 128.).round() as i32;
        // The two triangle banks run at half the increment of the sine and noise.
        let increment =
            phase_increment(pitch) >> u32::from(wave == TRIANGLE || wave == NES_TRIANGLE);
        let waveform = Waveform::select(wave, pitch, crush);
        // Count the 32 MHz timer cycles directly. This also keeps the sample
        // boundaries exact at integer host rates that do not divide its clock.
        let native_tick = 666. * ctx.audio.sample_rate.max(1.);
        for i in 0..ctx.outs.audio(0).len() {
            let enabled = ctx.ins.len() < 4 || crate::dsp::inlet(ctx, 3, i) > 0.;
            self.clock += 32_000_000.;
            while self.clock >= native_tick {
                self.clock -= native_tick;
                if enabled {
                    self.tick(increment, &waveform);
                } else {
                    self.dac = 2048;
                }
            }
            ctx.outs.audio(0)[i] = (self.dac as f32 - 2048.) / 2048.;
        }
        DoneAction::Nothing
    }
}
