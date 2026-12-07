//! Warps cross-modulation before the output converter.

mod carrier;
pub(crate) mod panel;
pub(crate) mod shifter;
pub(crate) mod vocoder;

use crate::dsp::inlet;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

const FOLD: &[u8; 4097 * 2] = include_bytes!("tables/fold.i16le");

// Both 48-tap filters are symmetric. The interpolator has six times the gain.
#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const UP: [f32; 24] = [
     4.357278576e-04, -2.297029461e-03, -4.703810602e-03, -8.774604727e-03,
    -1.433899145e-02, -2.112793398e-02, -2.853108802e-02, -3.552868193e-02,
    -4.069862931e-02, -4.228981313e-02, -3.836519645e-02, -2.700780696e-02,
    -6.569014106e-03,  2.407089704e-02,  6.526452513e-02,  1.164165703e-01,
     1.758932961e-01,  2.410483237e-01,  3.083744498e-01,  3.737697127e-01,
     4.328923682e-01,  4.815728403e-01,  5.162355916e-01,  5.342582974e-01,
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct CrossMod {
    modulator: [f32; 8],
    carrier: [f32; 8],
    output: [f32; 48],
}

struct Parameters {
    mode: usize,
    balance: f32,
    timbre: f32,
    gains: (f32, f32),
}

fn crossfade(timbre: f32) -> (f32, f32) {
    let phase = timbre * 256.;
    let knot = |i: f32| {
        let angle = (1.04 * (i / 257.) - 0.02).clamp(0., 1.) * FRAC_PI_2;
        angle.sin_cos()
    };
    let (s, c) = knot(phase.floor());
    let (s1, c1) = knot(phase.floor() + 1.);
    (
        (s + (s1 - s) * phase.fract()) * FRAC_1_SQRT_2,
        (c + (c1 - c) * phase.fract()) * FRAC_1_SQRT_2,
    )
}

impl Parameters {
    fn new(position: f32, timbre: f32) -> Self {
        let position = position.clamp(0., 5.);
        let timbre = timbre.clamp(0., 1.);
        // The first six panel marks occupy 0 through 5/8 of the algorithm pot.
        let timbre = timbre * (1. + position * 0.125 * (timbre - 1.));
        let gains = if position < 1. {
            crossfade(timbre)
        } else {
            (0., 0.)
        };
        Self {
            mode: position as usize,
            balance: position.fract(),
            timbre,
            gains,
        }
    }

    fn apply(&self, m: f32, c: f32) -> f32 {
        let a = self.algorithm(self.mode, m, c);
        if self.balance == 0. {
            return a;
        }
        let b = self.algorithm(self.mode + 1, m, c);
        a + (b - a) * self.balance
    }

    fn algorithm(&self, mode: usize, m: f32, c: f32) -> f32 {
        let t = self.timbre;
        match mode {
            0 => m * self.gains.0 + c * self.gains.1,
            1 => {
                let summed = (m + c + m * c * 0.25) * (0.02 + t);
                let index = (summed * (2048. / (2.25 * 1.02))).clamp(-2048., 2048.);
                // The original interpolates a signed offset truncated toward zero.
                let i = (2048 + index as i32) as usize;
                let read = |i: usize| {
                    f32::from(i16::from_le_bytes([FOLD[2 * i], FOLD[2 * i + 1]])) / 32768.
                };
                let a = read(i);
                a + (read((i + 1).min(4096)) - a) * index.fract()
            }
            2 => {
                let diode = |x: f32| {
                    let d = x.abs() - 0.667;
                    let v = d + d.abs();
                    0.043_247_66 * (v * v) * x.signum()
                };
                let ring = (diode(m + 2. * c) + diode(m - 2. * c)) * (4. + t * 24.);
                ring * (27. + ring * ring) / (27. + 9. * ring * ring)
            }
            3 => {
                let ring = 4. * m * c * (1. + t * 8.);
                ring / (1. + ring.abs())
            }
            4 => {
                let pcm = |x: f32| (x * 32768.) as i16;
                let xor = f32::from(pcm(m) ^ pcm(c)) / 32768.;
                let sum = (m + c) * 0.7;
                sum + (xor - sum) * t
            }
            5 => {
                let stronger = m.abs() > c.abs();
                let sequence = [
                    m.min(c),
                    if c > 0.05 { c } else { m },
                    if stronger { m } else { c },
                    if stronger { m.abs() } else { -c.abs() },
                ];
                let position = t * 2.995;
                let i = position as usize;
                sequence[i] + (sequence[i + 1] - sequence[i]) * position.fract()
            }
            _ => m,
        }
    }
}

impl CrossMod {
    fn tick(&mut self, m: f32, c: f32, mut apply: impl FnMut(f32, f32) -> f32) -> f32 {
        self.modulator.rotate_right(1);
        self.carrier.rotate_right(1);
        self.modulator[0] = m;
        self.carrier[0] = c;
        self.output.rotate_right(6);
        for phase in 0..6 {
            let mut m = 0.;
            let mut c = 0.;
            // Reverse accumulation follows the nesting of the upstream FIR.
            for i in (0..8).rev() {
                let tap = i * 6 + phase;
                let h = UP[tap.min(47 - tap)];
                m += self.modulator[i] * h;
                c += self.carrier[i] * h;
            }
            self.output[5 - phase] = apply(m, c);
        }
        let mut sample = 0.;
        for i in (0..48).rev() {
            sample += self.output[i] * (UP[i.min(47 - i)] / 6.);
        }
        sample
    }
}

impl Unit for CrossMod {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let position = ctx.ins.control(2);
        if position < 0. || !position.is_finite() {
            // Re-enter the filtered path with silence in its delay lines.
            *self = Self::zeroed();
            for i in 0..ctx.outs.audio(0).len() {
                ctx.outs.audio(0)[i] = inlet(ctx, 4, i);
            }
            return DoneAction::Nothing;
        }
        let timbre = ctx.ins.control(3);
        let p = Parameters::new(position, if timbre.is_finite() { timbre } else { 0. });
        for i in 0..ctx.outs.audio(0).len() {
            let m = inlet(ctx, 0, i).clamp(-1., 1.);
            let c = inlet(ctx, 1, i).clamp(-1., 1.);
            ctx.outs.audio(0)[i] = self.tick(m, c, |m, c| p.apply(m, c));
        }
        DoneAction::Nothing
    }
}
