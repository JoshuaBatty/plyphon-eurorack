//! Frames' coupled wavetable oscillators for the four VCA gains.
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const INCREMENTS: &[u8; 159 * 4] = include_bytes!("tables/increments.u32le");
const WAVES: &[u8; 18 * 257] = include_bytes!("tables/lfo-waves.u8");
// One update for four 562-cycle timer periods at 72 MHz.
const CLOCK: f64 = 72_000_000.;
const DIVISOR: f64 = 2248.;

fn increment(frequency: i32) -> u32 {
    let octave = frequency / 5040;
    let position = frequency % 5040;
    let i = (position >> 5) as usize * 4;
    let read = |i: usize| u32::from_le_bytes(INCREMENTS[i..i + 4].try_into().unwrap());
    let a = read(i);
    (a + (((read(i + 4) - a) * (position & 31) as u32) >> 5)) << octave
}

fn wave(number: usize, phase: u32) -> i32 {
    let i = number * 257 + (phase >> 24) as usize;
    let a = i32::from(WAVES[i]);
    let delta = i32::from(WAVES[i + 1]) - a;
    let value = (a << 8) + (delta.wrapping_mul((phase & 0xff_ffff) as i32) >> 16) - 32768;
    i32::from(value as i16)
}

struct Settings {
    increments: [u32; 4],
    phase_step: u32,
    locked: bool,
    shape: u16,
    shape_step: i16,
    coupling: i32,
}

impl Settings {
    fn read(ctx: &ProcessCtx<'_>) -> Self {
        let word = |i| (ctx.ins.control(i).clamp(0., 1.) * 65535.).round() as i32;
        let frequency = word(0);
        let spread = word(3) - 32768;
        let raw = word(4) - 32768;
        let nonlinear = |x: i32| (x + 3 * (((x * x) >> 15) * x.signum())) >> 2;
        let pitch_step = -((5040 * nonlinear(spread.min(0))) >> 15);
        Self {
            increments: std::array::from_fn(|i| increment(frequency + i as i32 * pitch_step)),
            phase_step: (spread.max(0) as u32) << 15,
            locked: spread >= 0,
            shape: word(1) as u16,
            shape_step: ((word(2) - 32768) >> 1) as i16,
            coupling: (nonlinear(raw) >> 4) * 10,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct PolyLfo {
    remaining: f64,
    phase: [u32; 4],
    sine: [i16; 4],
    gain: [f32; 4],
}

impl PolyLfo {
    fn tick(&mut self, settings: &Settings) {
        if settings.locked {
            self.phase[0] = self.phase[0].wrapping_add(settings.increments[0]);
            for i in 1..4 {
                self.phase[i] = self.phase[i - 1].wrapping_add(settings.phase_step);
            }
        } else {
            for (phase, increment) in self.phase.iter_mut().zip(settings.increments) {
                *phase = phase.wrapping_add(increment);
            }
        }
        let mut shape = settings.shape;
        for i in 0..4 {
            // The original updates neighbours in channel order, so some of
            // these sine values already belong to the current tick.
            let neighbour = (i + if settings.coupling > 0 { 1 } else { 3 }) % 4;
            let modulation = i32::from(self.sine[neighbour]) * settings.coupling.abs();
            let phase = self.phase[i].wrapping_add_signed(modulation);
            let table = usize::from(shape >> 12);
            let a = wave(table, phase);
            let b = wave(table + 1, phase);
            let mixed = a + ((b - a).wrapping_mul(i32::from(shape << 4)) >> 16);
            self.sine[i] = wave(17, phase) as i16;
            // Unity DSP gain corresponds to the full-scale linear VCA command.
            self.gain[i] = (i32::from(mixed as i16) + 32768) as f32 / 65535.;
            shape = shape.wrapping_add_signed(settings.shape_step);
        }
    }
}

impl Unit for PolyLfo {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for i in 0..4 {
            ctx.outs.audio(i).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let period = ctx.audio.sample_rate.max(1.) * DIVISOR;
        let frames = ctx.outs.audio(0).len();
        if ctx.ins.control(5) < 1. {
            // Pause the oscillators. The common refresh clock keeps running.
            self.remaining = (self.remaining - frames as f64 * CLOCK).rem_euclid(period);
            return self.init(ctx);
        }
        let settings = Settings::read(ctx);
        for i in 0..frames {
            if self.remaining == 0. {
                self.tick(&settings);
                self.remaining = period;
            }
            for (lane, value) in self.gain.iter().enumerate() {
                ctx.outs.audio(lane)[i] = *value;
            }
            self.remaining -= CLOCK;
            while self.remaining < 0. {
                self.tick(&settings);
                self.remaining += period;
            }
        }
        DoneAction::Nothing
    }
}
