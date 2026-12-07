//! Center-aligned timer pulses with optional master overflow sync.
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const COUNTS: &[u8; 97 * 2] = include_bytes!("tables/timer-count.u16le");

#[derive(Clone, Copy)]
struct Pulse {
    step: f64,
    compare: f64,
}

impl Pulse {
    fn new(hz: f32, width: f32, slow: &mut u32, rate: f64) -> Self {
        let pitch = ((69. + 12. * (hz.clamp(8., 12000.) / 440.).log2()) * 128.).round() as i32;
        if pitch < (24 << 7) {
            *slow = 1;
        } else if pitch > (104 << 7) {
            *slow = 0;
        }
        let (base, divisor) = if *slow != 0 { (-12, 64.) } else { (24, 8.) };
        let offset = pitch - (base << 7);
        let octave = 12 << 7;
        let note = offset.rem_euclid(octave) as usize;
        let read = |i: usize| u32::from(u16::from_le_bytes([COUNTS[2 * i], COUNTS[2 * i + 1]]));
        let index = note >> 4;
        let top = read(index) - (((read(index) - read(index + 1)) * (note as u32 & 15)) >> 4);
        let period = top >> (offset.max(0) / octave);
        let code = ((1. - width.clamp(0., 1.)) * 256.).round().clamp(6., 250.) as u32;
        let compare = f64::from((period * code) >> 8) / f64::from(period);
        Self {
            step: 32_000_000. / (2. * divisor * f64::from(period) * rate),
            compare,
        }
    }

    // Integral of the high portion of each up/down cycle. Integrating between
    // sample edges retains short pulses even when a reset lands inside a sample.
    fn high_until(self, phase: f64) -> f64 {
        let edge = self.compare * 0.5;
        phase.floor() * (1. - self.compare) + (phase.fract() - edge).clamp(0., 1. - self.compare)
    }

    fn high(self, phase: f64, length: f64) -> f64 {
        self.high_until(phase + length) - self.high_until(phase)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Timers {
    phase: [f64; 3],
    slow: [u32; 3],
    _padding: u32,
}

impl Unit for Timers {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for i in 0..3 {
            ctx.outs.audio(i).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(6) as i32;
        if mode == 0 {
            for i in 0..3 {
                ctx.outs.audio(i).fill(0.);
            }
            return DoneAction::Nothing;
        }
        let pulses: [Pulse; 3] = std::array::from_fn(|i| {
            Pulse::new(
                ctx.ins.control(i),
                ctx.ins.control(i + 3),
                &mut self.slow[i],
                ctx.audio.sample_rate.max(1.),
            )
        });
        for i in 0..ctx.outs.audio(0).len() {
            let master = self.phase[0] + pulses[0].step;
            let wraps = master.floor();
            for (lane, pulse) in pulses.iter().copied().enumerate() {
                let phase = self.phase[lane];
                let (area, next) = if lane == 1 && mode == 2 && wraps >= 1. {
                    let ratio = pulse.step / pulses[0].step;
                    let first = (1. - self.phase[0]) * ratio;
                    let tail = master.fract() * ratio;
                    (
                        pulse.high(phase, first)
                            + (wraps - 1.) * pulse.high_until(ratio)
                            + pulse.high_until(tail),
                        tail,
                    )
                } else {
                    (pulse.high(phase, pulse.step), phase + pulse.step)
                };
                // Retain the master's sample-start phase until the slave is processed.
                if lane != 0 {
                    self.phase[lane] = next.fract();
                }
                ctx.outs.audio(lane)[i] = (2. * area / pulse.step - 1.) as f32;
            }
            self.phase[0] = master.fract();
        }
        DoneAction::Nothing
    }
}
