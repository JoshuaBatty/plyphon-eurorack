//! Single-sideband frequency shifting with independent quadrature carriers.

use super::crossfade;
use crate::dsp::{inlet, semitones_to_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const WAVES: &[u8; 4 * 1025 * 2] = include_bytes!("tables/quadrature.i16le");
// Alternating poles form two all-pass chains whose outputs are 90 degrees apart.
#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const POLES: [f32; 17] = [
    0.9999174437, 0.9997160329, 0.9993897602, 0.9987952776, 0.9976718129,
    0.9955280098, 0.9914315323, 0.9836199785, 0.9688016569, 0.9409767040,
    0.8897147107, 0.7984785110, 0.6454684139, 0.4118108699, 0.09725667152,
    -0.2775386379, -0.7176356738,
];

fn split(state: &mut [[f32; 2]; 17], coeff: &[f32; 17], input: f32) -> [f32; 2] {
    let mut pair = [input; 2];
    for (i, ([x, y], &c)) in state.iter_mut().zip(coeff).enumerate() {
        let channel = &mut pair[i % 2];
        let next = c * (*channel - *y) + *x;
        *x = *channel;
        *y = next;
        *channel = next;
    }
    pair
}

fn frequency(pot: f32, cv: f32) -> f32 {
    let d = pot - 0.5;
    let linear = (1. - 14. * d * d).max(0.);
    let shift = 2. * (pot + linear * cv - 0.5);
    let f = shift.abs();
    let hz = if f <= 0.4 {
        f * f * f * 62.5
    } else {
        4. * semitones_to_ratio(180. * (f - 0.4))
    };
    hz * semitones_to_ratio(cv * 60. * (1. - linear) * shift.signum()) * shift.signum()
}

fn wave(shape: usize, phase: f32) -> [f32; 2] {
    if shape == 0 {
        let (s, c) = (phase * std::f32::consts::TAU).sin_cos();
        return [-s, -c];
    }
    let index = phase.fract() * 1024.;
    std::array::from_fn(|ch| {
        let base = ((shape - 1) * 2 + ch) * 1025 + index as usize;
        let at =
            |i: usize| f32::from(i16::from_le_bytes([WAVES[i * 2], WAVES[i * 2 + 1]])) / 32767.;
        let a = at(base);
        a + (at(base + 1) - a) * index.fract()
    })
}

/// Filter and oscillator history, plus the control ramp across host blocks.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Shifter {
    carrier: [[f32; 2]; 17],
    modulator: [[f32; 2]; 17],
    phase: f32,
    feedback: f32,
    current: [f32; 6],
    target: [f32; 6],
    step: [f32; 6],
    remaining: u32,
}

impl Shifter {
    fn oscillator(&mut self, increment: f32, shape: f32) -> [f32; 2] {
        self.phase += increment;
        if self.phase <= 0. {
            self.phase += 1.;
        } else if self.phase >= 1. {
            self.phase -= 1.;
        }
        let shape = shape.clamp(0., 1.) * 1.9999;
        let a = wave(shape as usize, self.phase);
        if shape == 0. {
            return a;
        }
        let b = wave(shape as usize + 1, self.phase);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * shape.fract())
    }
}

impl Unit for Shifter {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(2) as u32;
        if mode == 0 {
            *self = Self::zeroed();
            return self.init(ctx);
        }
        let knob = |port, low| {
            let v = ctx.ins.control(port);
            if v.is_finite() {
                v.clamp(low, 1.)
            } else {
                0.
            }
        };
        let rate = ctx.audio.sample_rate as f32;
        let ratio = rate / 96000.;
        let coefficients = POLES.map(|p| {
            // Bilinear pole mapping keeps the phase split in the same audio band.
            -((ratio - 1.) + (ratio + 1.) * p) / ((ratio + 1.) + (ratio - 1.) * p)
        });
        let feedback_lp = if rate == 96000. {
            0.2
        } else {
            1. - 0.8_f32.powf(1. / ratio)
        };
        let pot = knob(3, 0.);
        let cv = knob(4, -1.);
        let external = mode >= 4;
        // The external carrier leaves the internal oscillator parked.
        let target = [
            if external {
                self.target[0]
            } else {
                (frequency(pot, cv) / rate).clamp(-0.25, 0.25)
            },
            if external {
                self.target[1]
            } else {
                (mode - 1) as f32 * 0.5
            },
            (pot + cv).clamp(0., 1.),
            knob(5, 0.),
            knob(6, 0.),
            knob(7, 0.),
        ];
        if target != self.target {
            self.target = target;
            self.remaining = (60. * ratio).round().max(1.) as u32;
            self.step =
                std::array::from_fn(|i| (target[i] - self.current[i]) / self.remaining as f32);
        }
        let settled = crossfade(target[3]);
        let pcm = |v: f32| f32::from((v * 32768.) as i16) / 32768.;
        for i in 0..ctx.outs.audio(0).len() {
            let ramping = self.remaining > 0;
            if ramping {
                for (x, dx) in self.current.iter_mut().zip(self.step) {
                    *x += dx;
                }
                self.remaining -= 1;
            }
            let [increment, shape, angle, balance, feedback, mix] = self.current;
            let left = pcm(inlet(ctx, 0, i));
            let mut input = pcm(inlet(ctx, 1, i));
            let [ci, cq] = if external {
                let [x, y] = split(&mut self.carrier, &coefficients, left);
                let (s, c) = (angle * std::f32::consts::TAU).sin_cos();
                [s * x + c * y, s * y - c * x]
            } else {
                input += left;
                self.oscillator(increment, shape)
            };
            let mut amount = feedback * (2. - feedback);
            amount *= 2. - amount;
            let max_fb = 1. + 2. * (balance - 0.5) * (balance - 0.5);
            let drive = (input + max_fb * self.feedback * amount).clamp(-3., 3.);
            let clipped = drive * (27. + drive * drive) / (27. + 9. * drive * drive);
            let [mi, mq] = split(
                &mut self.modulator,
                &coefficients,
                input + amount * (clipped - input),
            );
            let (a, b) = (ci * mi, cq * mq);
            let (up, down) = (a - b, a + b);
            let (fade_in, fade_out) = if ramping { crossfade(balance) } else { settled };
            let main = up * fade_in + down * fade_out;
            let aux = down * fade_in + up * fade_out;
            self.feedback += feedback_lp * (main - self.feedback);
            ctx.outs.audio(0)[i] = pcm(main + (1. - mix) * (input - main));
            ctx.outs.audio(1)[i] = pcm(aux + (1. - mix) * (input - aux));
            if ramping && self.remaining == 0 {
                self.current = self.target;
            }
        }
        DoneAction::Nothing
    }
}
