//! The Marbles T generator schedules two slave ramps against one jittered master.
use super::{ramp_extractor::RampExtractor, RandomLoop, WORD_RANGE};
use crate::dsp::table;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const DISTRIBUTIONS: &[u8; 5 * 9 * 387 * 4] = include_bytes!("tables/distributions.f32le");
const LOGIT: &[u8; 257 * 4] = include_bytes!("tables/logit.f32le");
const INPUT_RATIOS: [[u32; 2]; 9] = [
    [1, 4],
    [1, 3],
    [1, 2],
    [2, 3],
    [1, 1],
    [3, 2],
    [2, 1],
    [3, 1],
    [4, 1],
];

fn distribution(bias: usize, spread: usize) -> &'static [u8] {
    let i = (bias.min(4) * 9 + spread.min(8)) * 387 * 4;
    &DISTRIBUTIONS[i..i + 387 * 4]
}

fn pulse_width(u: f32, average: f32, variation: f32) -> f32 {
    if variation == 0.0 {
        return 0.05 + 0.9 * average;
    }
    0.05 + 0.9 * beta_sample(u, variation, average)
}

pub(super) fn beta_sample(u: f32, variation: f32, average: f32) -> f32 {
    let flip = average > 0.5;
    let uniform = if flip { 1.0 - u } else { u };
    let bias = if flip { 1.0 - average } else { average } * 8.0;
    let spread = variation * 8.0;
    let index = if uniform <= 0.05 {
        129.0 + uniform * 20.0 * 128.0
    } else if uniform >= 0.95 {
        258.0 + (uniform - 0.95) * 20.0 * 128.0
    } else {
        uniform * 128.0
    };
    let row = |b| {
        let a = table(distribution(b, spread as usize), index);
        let z = table(distribution(b, spread as usize + 1), index);
        a + (z - a) * spread.fract()
    };
    let a = row(bias as usize);
    let z = row(bias as usize + 1);
    let value = a + (z - a) * bias.fract();
    if flip {
        1.0 - value
    } else {
        value
    }
}

fn jitter_ratio(uniform: f32, amount: f32) -> f32 {
    let beta = table(distribution(4, 3), uniform * 128.0);
    crate::dsp::lookup_pitch_ratio((beta * 2.0 - 1.0) * (amount * amount * amount * amount * 36.0))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SlaveRamp {
    phase: f32,
    limit: f32,
    ratio: f32,
    width: f32,
    target: f32,
    pulse_length: u32,
    bernoulli: u32,
    must_complete: u32,
}

impl SlaveRamp {
    fn init(&mut self) {
        *self = Self {
            limit: 0.9999,
            ratio: 1.,
            target: 1.,
            ..Self::zeroed()
        };
    }

    fn divide(&mut self, length: i32, ratio: [u8; 2], width: f32) {
        self.bernoulli = 0;
        self.phase = 0.0;
        self.limit = length as f32 * 0.9999;
        self.ratio = f32::from(ratio[0]) / f32::from(ratio[1]);
        self.width = width;
        self.target = 1.0;
        self.pulse_length = 0;
    }

    fn schedule(&mut self, complete: bool, width: f32) {
        self.bernoulli = 1;
        if self.must_complete != 0 {
            self.phase = 0.0;
            self.width = width;
            self.pulse_length = 0;
        }
        self.ratio = (1.0 - self.phase) * if complete { 1.0 } else { 0.5 };
        self.must_complete = u32::from(complete);
    }

    fn process(&mut self, frequency: f32, trigger_samples: u32) -> (bool, f32) {
        let phase = if self.bernoulli != 0 {
            self.phase += frequency * self.ratio;
            self.phase.min(1.0)
        } else {
            self.phase = (self.phase + frequency).min(self.limit);
            let phase = self.phase * self.ratio;
            if phase > self.target {
                self.pulse_length = 0;
                self.target += 1.0;
            }
            phase.fract()
        };
        let high = if self.width == 0.0 {
            self.pulse_length < trigger_samples && phase <= 0.5
        } else {
            phase < self.width
        };
        self.pulse_length = self.pulse_length.saturating_add(1);
        (high, phase)
    }
}

#[derive(Clone, Copy)]
struct DividerPattern {
    length: i32,
    ratios: [[u8; 2]; 2],
}

const fn pattern(length: i32, left: [u8; 2], right: [u8; 2]) -> DividerPattern {
    DividerPattern {
        length,
        ratios: [left, right],
    }
}

const CLUSTERS: [DividerPattern; 17] = [
    pattern(1, [1, 1], [1, 1]),
    pattern(1, [1, 1], [2, 1]),
    pattern(2, [1, 2], [1, 1]),
    pattern(1, [1, 1], [4, 1]),
    pattern(2, [1, 2], [2, 1]),
    pattern(2, [1, 1], [3, 2]),
    pattern(4, [1, 4], [4, 1]),
    pattern(4, [1, 4], [2, 1]),
    pattern(2, [1, 2], [3, 2]),
    pattern(1, [1, 1], [8, 1]),
    pattern(1, [1, 1], [3, 1]),
    pattern(3, [1, 3], [1, 1]),
    pattern(4, [1, 1], [5, 4]),
    pattern(4, [1, 2], [5, 4]),
    pattern(1, [1, 1], [6, 1]),
    pattern(3, [1, 3], [2, 1]),
    pattern(1, [1, 1], [16, 1]),
];

const DIVIDERS: [DividerPattern; 17] = [
    pattern(8, [8, 1], [1, 8]),
    pattern(6, [6, 1], [1, 6]),
    pattern(4, [4, 1], [1, 4]),
    pattern(3, [3, 1], [1, 3]),
    pattern(2, [2, 1], [1, 2]),
    pattern(6, [3, 2], [2, 3]),
    pattern(12, [4, 3], [3, 4]),
    pattern(20, [5, 4], [4, 5]),
    pattern(1, [1, 1], [1, 1]),
    pattern(20, [4, 5], [5, 4]),
    pattern(12, [3, 4], [4, 3]),
    pattern(6, [2, 2], [3, 2]),
    pattern(2, [1, 2], [2, 1]),
    pattern(3, [1, 3], [3, 1]),
    pattern(4, [1, 4], [4, 1]),
    pattern(6, [1, 6], [6, 1]),
    pattern(8, [1, 8], [8, 1]),
];

const DRUMS: [[u8; 8]; 18] = [
    [1, 0, 0, 0, 2, 0, 0, 0],
    [0, 0, 1, 0, 2, 0, 0, 0],
    [1, 0, 1, 0, 2, 0, 0, 0],
    [0, 0, 1, 0, 2, 0, 0, 2],
    [1, 0, 1, 0, 2, 0, 1, 0],
    [0, 2, 1, 0, 2, 0, 0, 2],
    [1, 0, 0, 0, 2, 0, 1, 0],
    [0, 2, 1, 0, 2, 0, 1, 2],
    [1, 0, 0, 1, 2, 0, 0, 0],
    [0, 2, 1, 1, 2, 0, 1, 2],
    [1, 0, 0, 1, 2, 0, 1, 0],
    [0, 2, 1, 1, 2, 2, 1, 2],
    [1, 0, 0, 1, 2, 0, 1, 2],
    [0, 2, 0, 1, 2, 0, 1, 2],
    [1, 0, 1, 1, 2, 0, 1, 2],
    [2, 0, 1, 2, 0, 1, 2, 0],
    [1, 2, 1, 1, 2, 0, 1, 2],
    [2, 0, 1, 2, 0, 1, 2, 2],
];
struct Controls {
    model: usize,
    bias: f32,
    memory: f32,
    length: u32,
    width: f32,
    variation: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct TGenerator {
    sequence: RandomLoop,
    external: RampExtractor,
    slave: [SlaveRamp; 2],
    phase: f32,
    multiplier: f32,
    drift: f32,
    last_external: f32,
    previous_clock: u32,
    previous_reset: u32,
    external_clock: u32,
    divider_length: i32,
    divider_index: u32,
    drum_step: u32,
    drum_pattern: u32,
    history: [u32; 16],
    history_pos: u32,
    streak: [u32; 2],
}

impl TGenerator {
    fn vector(&mut self, c: &Controls) -> [f32; 6] {
        let seed = self.sequence.next::<true>(c.memory, c.length);
        let mut word = (seed * WORD_RANGE) as u32;
        std::array::from_fn(|_| {
            let value = word as f32 / WORD_RANGE;
            word = word.wrapping_mul(1664525).wrapping_add(1013904223);
            value
        })
    }

    fn markov(&mut self, c: &Controls, v: &[f32; 6]) -> u32 {
        let pos = self.history_pos as usize;
        let bias = 1.5 * c.bias - 0.5;
        self.history[pos] = 0;
        let previous = |back| self.history[(pos + back) % 16];
        let mut mask = 0;
        for lane in 0..2 {
            let bit = 1 << lane;
            let periodic = previous(8) & bit != 0;
            let simultaneous = previous(8) & !bit != 0;
            let dense = previous(1) & bit != 0;
            let alternate = previous(4) & !bit != 0;
            let mut logit = -1.5 + if self.streak[lane] > 24 { 10.0 } else { 0.0 };
            logit += 8.0 * bias.abs() * if periodic { bias } else { -bias };
            logit -= 2.0 * if simultaneous { bias } else { -bias };
            if dense {
                logit -= bias;
            }
            if alternate {
                logit += bias;
            }
            let i = (logit.clamp(-10.0, 10.0) * 12.8 + 128.0) as usize * 4;
            let probability = f32::from_le_bytes(LOGIT[i..i + 4].try_into().unwrap());
            let hit = if c.memory >= v[4] {
                previous(c.length as usize) & bit != 0
            } else {
                v[2 + lane] < probability
            };
            if hit {
                mask |= bit;
                self.streak[lane] = 0;
            } else {
                self.streak[lane] = self.streak[lane].saturating_add(1);
            }
        }
        self.history[pos] = mask;
        self.history_pos = (self.history_pos + 15) % 16;
        mask
    }

    fn configure(&mut self, c: &Controls, v: &[f32; 6]) {
        let [_, _, left, right, _, _] = *v;
        if matches!(c.model, 2 | 5) {
            self.divider_length -= 1;
            if self.divider_length <= 0 {
                let pattern = if c.model == 5 {
                    let value = c.bias * 17.0 - 0.5;
                    let h = if value > self.divider_index as f32 {
                        -0.1
                    } else {
                        0.1
                    };
                    self.divider_index = ((value + h + 0.5) as u32).min(16);
                    DIVIDERS[self.divider_index as usize]
                } else {
                    let strength = (c.bias - 0.5).abs() * 2.0;
                    let u = left * (left + strength * strength * (1.0 - left)) * strength;
                    let mut pattern = CLUSTERS[((u * 17.0) as usize).min(16)];
                    if c.bias < 0.5 {
                        pattern.ratios.swap(0, 1);
                    }
                    pattern
                };
                self.divider_length = pattern.length;
                for (lane, slave) in self.slave.iter_mut().enumerate() {
                    slave.divide(
                        pattern.length,
                        pattern.ratios[lane],
                        pulse_width(v[lane], c.width, c.variation),
                    );
                }
            }
            return;
        }
        let mask = match c.model {
            1 => {
                if left > c.bias {
                    1
                } else {
                    2
                }
            }
            3 => {
                self.drum_step += 1;
                if self.drum_step >= 8 {
                    self.drum_step = 0;
                    let u = left * 2.0 * (c.bias - 0.5).abs();
                    self.drum_pattern = ((18.0 * u) as u32).min(17);
                    if c.bias <= 0.5 {
                        self.drum_pattern &= !1;
                    }
                }
                u32::from(DRUMS[self.drum_pattern as usize][self.drum_step as usize])
            }
            4 => u32::from(left > c.bias) | (u32::from(right <= c.bias) << 1),
            6 => {
                let none = 0.75 - (c.bias - 0.5).abs();
                let threshold = none + (1.0 - none) * (0.25 + c.bias * 0.5);
                if left <= none {
                    0
                } else if left > threshold {
                    1
                } else {
                    2
                }
            }
            _ => self.markov(c, v),
        };
        for (lane, slave) in self.slave.iter_mut().enumerate() {
            slave.schedule(
                mask & (1 << lane) != 0,
                pulse_width(v[lane], c.width, c.variation),
            );
        }
    }
}

impl Unit for TGenerator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.sequence.init::<true>(ctx.ins.control(5) as u32);
        self.multiplier = 1.0;
        for slave in &mut self.slave {
            slave.init();
        }
        for lane in 0..if ctx.ins.len() == 14 { 7 } else { 3 } {
            ctx.outs.audio(lane).fill(0.0);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let c = Controls {
            model: (ctx.ins.control(6) as usize).clamp(
                usize::from(ctx.ins.len() == 14 && ctx.ins.control(13) > 0.0),
                7,
            ),
            bias: ctx.ins.control(2).clamp(0.0, 1.0),
            memory: ctx.ins.control(3).clamp(0.0, 1.0),
            length: (ctx.ins.control(4) as u32).clamp(1, 16),
            width: ctx.ins.control(8).clamp(0.0, 1.0),
            variation: ctx.ins.control(9).clamp(0.0, 1.0),
        };
        if c.model == 0 {
            for lane in 0..if ctx.ins.len() == 14 { 7 } else { 3 } {
                ctx.outs.audio(lane).fill(0.0);
            }
            return DoneAction::Nothing;
        }
        let sr = ctx.audio.sample_rate as f32;
        let trigger_samples = (sr * 0.001).round().max(1.0) as u32;
        let clocks = ctx.ins.audio(0);
        let resets = ctx.ins.audio(11);
        let mut ratio = INPUT_RATIOS[(ctx.ins.control(10) as usize).min(8)];
        let range = (ctx.ins.control(12) as usize).min(2);
        if range == 0 {
            ratio[1] *= 4;
        } else if range == 2 {
            ratio[0] *= 4;
        }
        while ratio[0].is_multiple_of(2) && ratio[1].is_multiple_of(2) {
            ratio[0] /= 2;
            ratio[1] /= 2;
        }
        let internal_frequency =
            ctx.ins.control(1).clamp(0.0, 32.0) * [0.25, 1.0, 4.0][range] * (1.0 / sr);
        let external_clock = internal_frequency == 0.0;
        if external_clock && self.external_clock == 0 {
            self.external.start(sr);
        }
        self.external_clock = u32::from(external_clock);
        let jitter = ctx.ins.control(7).clamp(0.0, 1.0);
        self.sequence.step %= c.length;
        for i in 0..ctx.outs.audio(0).len() {
            let high = clocks.get(i).copied().unwrap_or_else(|| ctx.ins.control(0)) > 0.0;
            let reset_high = resets
                .get(i)
                .copied()
                .unwrap_or_else(|| ctx.ins.control(11))
                > 0.0;
            let mut reset = reset_high && self.previous_reset == 0;
            let frequency = if external_clock {
                let phase = self.external.process::<true>(
                    sr,
                    ratio,
                    high,
                    self.previous_clock != 0,
                    &mut reset,
                );
                let difference = phase - self.last_external;
                self.last_external = phase;
                difference + f32::from(difference < 0.0)
            } else {
                internal_frequency
            };
            self.previous_clock = u32::from(high);
            self.previous_reset = u32::from(reset_high);
            if reset {
                for slave in &mut self.slave {
                    slave.init();
                    slave.phase = 1.0;
                }
                self.sequence.step = c.length - 1;
                self.divider_length = 0;
                self.drum_step = 8;
                if c.model != 5 {
                    let v = self.vector(&c);
                    self.configure(&c, &v);
                }
            }
            let speed = frequency * self.multiplier;
            self.phase += speed;
            self.drift += frequency - speed;
            if self.phase > 1.0 {
                self.phase -= 1.0;
                let v = self.vector(&c);
                self.multiplier = jitter_ratio(v[5], jitter)
                    * if self.drift > 0.0 {
                        1.0 + self.drift
                    } else {
                        1.0 / (1.0 - self.drift)
                    };
                self.configure(&c, &v);
            }
            if !external_clock {
                self.last_external = self.phase;
            }
            let speed = frequency * self.multiplier;
            let (left_gate, left_phase) = self.slave[0].process(speed, trigger_samples);
            let (right_gate, right_phase) = self.slave[1].process(speed, trigger_samples);
            ctx.outs.audio(0)[i] = f32::from(left_gate);
            ctx.outs.audio(1)[i] = f32::from(self.phase < 0.5);
            ctx.outs.audio(2)[i] = f32::from(right_gate);
            if ctx.ins.len() == 14 {
                ctx.outs.audio(3)[i] = left_phase;
                ctx.outs.audio(4)[i] = self.phase;
                ctx.outs.audio(5)[i] = right_phase;
                ctx.outs.audio(6)[i] = f32::from(reset);
            }
        }
        DoneAction::Nothing
    }
}
