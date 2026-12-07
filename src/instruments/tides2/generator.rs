//! Four-channel slope generator in eight-sample control intervals.
use super::{
    ratios, select,
    shaper::{fold, Shaper},
    Ratio,
};
use crate::dsp::{inlet, ramp_extractor::RampExtractor};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const CLOCK_RATIOS: [(f32, u32); 20] = [
    (0.0625, 16),
    (0.125, 8),
    (0.1666666, 6),
    (0.25, 4),
    (0.3333333, 3),
    (0.5, 2),
    (0.6666666, 3),
    (0.75, 4),
    (0.8, 5),
    (1., 1),
    (1., 1),
    (1.25, 4),
    (1.3333333, 3),
    (1.5, 2),
    (2., 1),
    (3., 1),
    (4., 1),
    (6., 1),
    (8., 1),
    (16., 1),
];
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Function {
    Ad,
    Loop,
    Ar,
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Output {
    Gates,
    Amplitude,
    Slope,
    Frequency,
}
struct Controls {
    function: Function,
    output: Output,
    audio: bool,
    hz: f32,
    width: f32,
    shape: f32,
    shift: f32,
    smooth: f32,
    clock: u32,
    ratio: usize,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Generator {
    extractor: RampExtractor,
    master: f32,
    phase: [f32; 4],
    frequency: [f32; 4],
    wraps: [u32; 4],
    ratio: [Ratio; 4],
    next_ratio: [Ratio; 4],
    selected: u32,
    controls: [f32; 5],
    shaper: [Shaper; 4],
    filter: [[f32; 2]; 4],
    gate: u32,
    gates: [u32; 8],
    clocks: [u32; 8],
    buffer: [[f32; 4]; 8],
    position: u32,
    enabled: u32,
    clocked: u32,
    output: u32,
}
const UNISON: Ratio = Ratio {
    factor: 1.,
    period: 1,
};
fn tame(f: f32, harmonics: f32, order: f32) -> f32 {
    let max = 0.5 * (1. / order);
    let a = (1. - (f * harmonics - max) / (0.5 - max)).clamp(0., 1.);
    a * a * a
}

impl Generator {
    fn advance(
        &mut self,
        c: &Controls,
        f: f32,
        width: [f32; 4],
        gate: bool,
        ramp: Option<f32>,
        next: &[Ratio; 4],
    ) {
        let rising = gate && self.gate == 0 && ramp.is_none();
        self.gate = u32::from(gate);
        let n = if c.output == Output::Frequency
            || c.output == Output::Slope && c.function == Function::Ar
        {
            4
        } else {
            1
        };
        match c.function {
            Function::Ad => {
                for (j, r) in next.iter().enumerate().take(n) {
                    if rising {
                        self.phase[j] = 0.;
                    }
                    self.frequency[j] = (f * r.factor).min(0.25);
                    self.phase[j] = ramp
                        .map_or(self.phase[j] + self.frequency[j], |p| p * r.factor)
                        .min(1.);
                }
            }
            Function::Ar => {
                let high = ramp.map_or(gate, |p| p < 0.5);
                for j in 0..n {
                    self.frequency[j] = if c.output == Output::Slope {
                        f
                    } else {
                        (f * next[j].factor).min(0.25)
                    };
                    let phase = &mut self.phase[j];
                    if *phase < 0.5 && !high {
                        *phase = 0.5;
                    } else if *phase > 0.5 && high {
                        *phase = 0.;
                    }
                    let pw = width[if c.output == Output::Frequency { 0 } else { j }];
                    let slope = if *phase < 0.5 {
                        0.5 / (1e-6 + pw)
                    } else {
                        0.5 / (1. + 1e-6 - pw)
                    };
                    *phase = (*phase + self.frequency[j] * slope).min(if high { 0.5 } else { 1. });
                }
            }
            Function::Loop if c.audio && c.output == Output::Frequency => {
                for (j, r) in next.iter().enumerate() {
                    self.frequency[j] = (f * r.factor).min(0.25);
                    self.phase[j] = if rising {
                        0.
                    } else {
                        (self.phase[j] + self.frequency[j]).fract()
                    };
                }
            }
            Function::Loop => {
                if rising {
                    self.master = 0.;
                    self.ratio[..n].copy_from_slice(&next[..n]);
                    self.wraps[..n].fill(0);
                }
                let master = ramp.unwrap_or(if rising { 0. } else { self.master + f });
                let wrap = ramp.map_or(master >= 1., |p| p < self.master);
                self.master = if ramp.is_none() && wrap {
                    master - 1.
                } else {
                    master
                };
                for (j, r) in next.iter().enumerate().take(n) {
                    self.frequency[j] = (f * self.ratio[j].factor).min(0.25);
                    if wrap {
                        self.wraps[j] += 1;
                        if self.wraps[j] >= self.ratio[j].period {
                            self.wraps[j] = 0;
                            self.ratio[j] = *r;
                        }
                    }
                    self.phase[j] =
                        ((self.master + self.wraps[j] as f32) * self.ratio[j].factor).fract();
                }
            }
        }
    }

    fn frame(&mut self, c: &Controls, widths: [f32; 4]) -> [f32; 4] {
        let [_, pw, shift, shape, amount] = self.controls;
        let looping = c.function == Function::Loop;
        let ar = c.function == Function::Ar;
        if c.output == Output::Gates || c.output == Output::Amplitude {
            let phase = self.phase[0];
            let f = self.frequency[0];
            let raw = self.shaper[0].slope(c.function, c.audio, phase, 0., f, pw);
            let shaped = self.shaper[0].shape(raw, shape, ar);
            if c.output == Output::Amplitude {
                let signal = fold(shaped, amount, looping) * if shift < 0. { -1. } else { 1. };
                return std::array::from_fn(|j| {
                    let gain = (1. - ((j + 1) as f32 - (shift * 5.1).abs()).abs()).max(0.);
                    signal * gain * if c.audio { 2. - gain } else { 1. }
                });
            }
            let reference = if looping && c.audio {
                raw
            } else {
                self.shaper[1].shape(raw, 8., ar)
            };
            let pulse_width = (96. * f).min(0.5);
            let (attack, release) = if looping && c.audio {
                (
                    self.shaper[2].pulse(phase, f, pw),
                    1. - self.shaper[3].pulse(phase, f, pulse_width),
                )
            } else {
                (
                    f32::from(phase >= if ar { 0.5 } else { pw }),
                    f32::from(if looping {
                        phase < pulse_width
                    } else {
                        phase >= 1.
                    }),
                )
            };
            [
                fold(shaped, amount, looping) * shift,
                if looping {
                    10. * reference - 5.
                } else {
                    8. * reference
                },
                attack * 8.,
                release * 8.,
            ]
        } else {
            let mut offset = 0.;
            std::array::from_fn(|j| {
                let individual = c.output == Output::Frequency || ar;
                let k = if individual { j } else { 0 };
                let width = if c.output == Output::Slope && c.function == Function::Ad {
                    widths[j]
                } else {
                    pw
                };
                let raw = self.shaper[j].slope(
                    c.function,
                    c.audio,
                    self.phase[k],
                    offset,
                    self.frequency[k],
                    width,
                );
                if c.output == Output::Slope {
                    offset -= shift * if c.audio { 1. / 3. } else { 0.25 };
                }
                fold(self.shaper[j].shape(raw, shape, ar), amount, looping)
            })
        }
    }

    fn render(&mut self, c: &Controls, rate: f32) {
        let mut ramp = [0.; 8];
        let mut f = if c.clock > 0 {
            self.extractor.process(
                rate,
                40.,
                c.audio,
                c.audio && c.function == Function::Ar,
                CLOCK_RATIOS[c.ratio],
                &self.clocks,
                &mut ramp,
            )
        } else {
            c.hz / rate
        };
        f = f.min(0.25);
        let mut pw = c.width;
        if !c.audio && pw < 0.5 {
            pw = 0.5 + 0.6 * (pw - 0.5) / ((pw - 0.5).abs() + 0.1);
        }
        if c.clock == 1 && c.function == Function::Ar {
            f *= 1. + 2. * (pw - 0.5).abs();
        }
        let harmonics = 3. + (pw - 0.5).abs() * 5.;
        let atten = tame(f, harmonics, 16.);
        let shape = 0.5 + (c.shape - 0.5) * atten;
        let smooth = if c.smooth > 0.5 {
            let harm = harmonics * (3. + (c.shape - 0.5).abs() * 2. * atten * 5.);
            0.5 + (c.smooth - 0.5) * tame(f, harm, 12.)
        } else {
            c.smooth
        };
        let shape = if c.function == Function::Loop && c.audio {
            shape * 3.9999
        } else {
            shape * 5.9999 + 5.
        };
        let target = [
            f,
            pw,
            2. * c.shift - 1.,
            shape,
            (2. * (smooth - 0.5)).max(0.),
        ];
        let deltas = std::array::from_fn::<_, 5, _>(|i| (target[i] - self.controls[i]) * 0.125);
        if c.output == Output::Frequency {
            self.selected = select(c.shift, self.selected);
            self.next_ratio = ratios(c.audio, self.selected);
        }
        let next = self.next_ratio;
        for (i, &r) in ramp.iter().enumerate() {
            for (x, d) in self.controls.iter_mut().zip(deltas) {
                *x += d;
            }
            let [f, pw, shift, _, _] = self.controls;
            let inc = if shift > 0. { 1. - pw } else { pw } * (shift * (1. / 3.));
            let widths = std::array::from_fn(|j| pw + inc * j as f32);
            self.advance(
                c,
                f,
                widths,
                self.gates[i] != 0,
                (c.clock == 1).then_some(r),
                &next,
            );
            self.buffer[i] = self.frame(c, widths);
        }
        if smooth < 0.5 {
            let a = smooth * 2.;
            let a = a * a;
            let a = a * a;
            let count = if c.output == Output::Gates { 1 } else { 4 };
            for (j, lp) in self.filter.iter_mut().enumerate().take(count) {
                let mut f = self.frequency[if c.output == Output::Frequency { j } else { 0 }] * 0.5;
                f += (1. - f) * a;
                for frame in &mut self.buffer {
                    lp[0] += f * (frame[j] - lp[0]);
                    lp[1] += f * (lp[0] - lp[1]);
                    frame[j] = lp[1];
                }
            }
        }
    }
}

impl Unit for Generator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for i in 0..4 {
            ctx.outs.audio(i).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let function = match ctx.ins.control(7) as u32 {
            1 => Function::Ad,
            2 => Function::Loop,
            3 => Function::Ar,
            _ => {
                self.enabled = 0;
                return self.init(ctx);
            }
        };
        if self.enabled == 0 {
            *self = Self {
                enabled: 1,
                ratio: [UNISON; 4],
                next_ratio: [UNISON; 4],
                controls: [0.01, 0., 0., 0., 0.],
                ..Self::zeroed()
            };
        }
        let output = ctx.ins.control(8) as u32;
        if self.output != output {
            self.filter = [[0.; 2]; 4];
            self.output = output;
        }
        let clock = ctx.ins.control(10) as u32;
        let rate = ctx.audio.sample_rate as f32;
        if clock != 0 && self.clocked == 0 {
            self.extractor.reset(rate);
        }
        self.clocked = clock;
        let control = |i| ctx.ins.control(i).clamp(0., 1.);
        let c = Controls {
            function,
            output: match output {
                1 => Output::Amplitude,
                2 => Output::Slope,
                3 => Output::Frequency,
                _ => Output::Gates,
            },
            audio: ctx.ins.control(9) > 0.,
            hz: ctx.ins.control(2).clamp(0.02, 4000.),
            width: control(3),
            shape: control(4),
            shift: control(5),
            smooth: control(6),
            clock,
            ratio: (ctx.ins.control(11) as usize).min(19),
        };
        for i in 0..ctx.outs.audio(0).len() {
            let k = self.position as usize;
            self.gates[k] = u32::from(inlet(ctx, 0, i) > 0.);
            self.clocks[k] = u32::from(inlet(ctx, 1, i) > 0.);
            for j in 0..4 {
                ctx.outs.audio(j)[i] = self.buffer[k][j] * 0.125;
            }
            self.position = (self.position + 1) % 8;
            if self.position == 0 {
                self.render(&c, rate);
            }
        }
        DoneAction::Nothing
    }
}
