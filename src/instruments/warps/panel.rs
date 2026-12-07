//! Warps' two driven inputs, cross-modulation/vocoder transition and auxiliary output.
use super::{
    carrier::{increment, Carrier},
    crossfade,
    vocoder::Vocoder,
    CrossMod, Parameters,
};
use crate::dsp::{held_sample_width, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

pub(super) const BLOCK: usize = 60;
type Signal = [f32; BLOCK];

fn clip(x: f32) -> f32 {
    let x = x.clamp(-3., 3.);
    x * (27. + x * x) / (27. + 9. * x * x)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Drive {
    level: f32,
    gains: [f32; 3],
}

impl Drive {
    fn process(&mut self, signal: &mut Signal, aux: &mut Signal, drive: f32, limit: f32) {
        let square = drive * drive;
        let a = drive * 0.5;
        let pre = a + (square * square * drive * 24. - a) * square;
        let post = 1. / clip(0.33 + drive * (2. - drive) * (pre - 0.33));
        let steps: [f32; 3] =
            std::array::from_fn(|k| ([drive, pre, post][k] - self.gains[k]) / BLOCK as f32);
        for (x, aux) in signal.iter_mut().zip(aux) {
            let error = *x * *x - self.level;
            self.level += error * if error > 0. { 0.1 } else { 0.0001 };
            let gated = *x * (10000. * self.level).min(1.);
            for (g, s) in self.gains.iter_mut().zip(steps) {
                *g += s;
            }
            *aux += gated * self.gains[0];
            let pre = self.gains[1] * gated;
            *x = pre + (clip(pre) * self.gains[2] - pre) * limit;
        }
    }
}

struct Controls {
    algorithm: f32,
    timbre: f32,
    carrier: u32,
    increment: f32,
    drive: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Panel {
    remaining: f64,
    bank: Vocoder,
    converter: CrossMod,
    carriers: [Carrier; 2],
    amps: [Drive; 2],
    input: [Signal; 2],
    output: [Signal; 2],
    held: [f32; 2],
    algorithm: f32,
    timbre: f32,
    cursor: u32,
    padding: u32,
}

impl Panel {
    fn block(&mut self, p: &Controls) {
        let vocoder = ((p.algorithm - 0.7) * 20. + 0.5).clamp(0., 1.);
        let [mut carrier, mut modulator] = self.input;
        let mut aux = [0.; BLOCK];
        if p.carrier == 0 {
            self.amps[0].process(&mut carrier, &mut aux, p.drive[0], 1. - vocoder);
        }
        self.amps[1].process(&mut modulator, &mut aux, p.drive[1], 1. - vocoder);
        if p.carrier != 0 {
            let pm = carrier;
            if vocoder == 0. {
                self.carriers[0].render(p.carrier - 1, p.increment, &pm, &mut aux);
                carrier = aux.map(|x| x * 0.5);
            } else {
                let gain = self.carriers[1].render(p.carrier + 1, p.increment, &pm, &mut aux);
                if vocoder >= 0.5 {
                    carrier = aux.map(|x| x * gain);
                } else {
                    self.carriers[0].render(p.carrier - 1, p.increment, &pm, &mut carrier);
                    for (a, b) in carrier.iter_mut().zip(&mut aux) {
                        let osc = *a;
                        let voc = *b;
                        *b = osc + (voc - osc) * (2. * vocoder);
                        *a = osc * 0.5 + (voc * gain - osc * 0.5) * (2. * vocoder);
                    }
                }
            }
        }
        let mut main = if vocoder >= 0.5 {
            let release = (4. * (p.algorithm - 0.75)).clamp(0., 1.);
            self.bank
                .render(modulator, carrier, release * (2. - release), p.timbre)
        } else {
            let at = (p.algorithm * 8.).min(5.999);
            let prev = (self.algorithm * 8.).min(5.999);
            let mut balance = if at as u32 != prev as u32 {
                at.fract()
            } else {
                prev.fract()
            };
            let skew = |a, t| t * (1. + a * (t - 1.));
            let mut timbre = skew(self.algorithm, self.timbre);
            let scale = 1. / (BLOCK * 6) as f32;
            let change = (skew(p.algorithm, p.timbre) - timbre) * scale;
            let sweep = (at.fract() - balance) * scale;
            std::array::from_fn(|i| {
                self.converter.tick(modulator[i], carrier[i], |m, c| {
                    let values = Parameters {
                        mode: at as usize,
                        balance,
                        timbre,
                        gains: if at < 1. { crossfade(timbre) } else { (0., 0.) },
                    };
                    let sample = values.apply(m, c);
                    timbre += change;
                    balance += sweep;
                    sample
                })
            })
        };
        let mix = 2. * vocoder.min(1. - vocoder);
        for (x, m) in main.iter_mut().zip(modulator) {
            *x += mix * (m - *x);
        }
        self.output = [
            main.map(|x| f32::from((x * 32768.) as i16) / 32768.),
            aux.map(|x| f32::from((x * 16384.) as i16) / 32768.),
        ];
        self.algorithm = p.algorithm;
        self.timbre = p.timbre;
    }
}

impl Unit for Panel {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for osc in &mut self.carriers {
            osc.init();
        }
        self.bank.reset();
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let position = ctx.ins.control(2);
        if position < 0. || !position.is_finite() {
            ctx.outs.audio(0).fill(0.);
            ctx.outs.audio(1).fill(0.);
            return DoneAction::Nothing;
        }
        let val = |i, max| {
            let x = ctx.ins.control(i);
            if x.is_finite() {
                x.clamp(0., max)
            } else {
                0.
            }
        };
        let p = Controls {
            algorithm: position.min(8.) * 0.125,
            timbre: val(3, 1.),
            carrier: val(4, 3.).round() as u32,
            increment: increment(val(5, 8000.).max(16.)),
            drive: [val(6, 1.), val(7, 1.)],
        };
        for i in 0..ctx.outs.audio(0).len() {
            let pair = [inlet(ctx, 0, i), inlet(ctx, 1, i)]
                .map(|x| f32::from((x * 32768.) as i16) / 32768.);
            let mut time = 96000.;
            let mut sum = [0_f64; 2];
            while time > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut time);
                if tick {
                    let k = self.cursor as usize;
                    self.held = [self.output[0][k], self.output[1][k]];
                    self.input[0][k] = pair[0];
                    self.input[1][k] = pair[1];
                    self.cursor = (self.cursor + 1) % BLOCK as u32;
                    if self.cursor == 0 {
                        self.block(&p);
                    }
                }
                for (s, x) in sum.iter_mut().zip(self.held) {
                    *s += f64::from(x) * width;
                }
            }
            for (ch, x) in sum.into_iter().enumerate() {
                ctx.outs.audio(ch)[i] = (x / 96000.) as f32;
            }
        }
        DoneAction::Nothing
    }
}
