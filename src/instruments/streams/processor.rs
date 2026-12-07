//! Streams excitation processors clocked independently of the host audio rate.
use super::{
    vactrol::{Coefficients, Vactrol},
    DETECTOR_RATE,
};
use crate::dsp::{filter::Filter, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const ENV_LINEAR: &[u8] = include_bytes!("tables/env-linear.u16le");
const ENV_EXPO: &[u8] = include_bytes!("tables/env-expo.u16le");
const INCREMENTS: &[u8] = include_bytes!("tables/env-increments.u32le");
const LORENZ_RATE: &[u8] = include_bytes!("tables/lorenz-rate.u32le");
const THRESHOLD: i32 = 13653;
pub(super) const ABOVE_UNITY: i32 = 32896;

fn word(table: &[u8], index: usize) -> i32 {
    u16::from_le_bytes(table[2 * index..][..2].try_into().unwrap()) as i32
}

pub(super) fn dword(table: &[u8], index: usize) -> i32 {
    i32::from_le_bytes(table[4 * index..][..4].try_into().unwrap())
}

fn amount_offset(value: i32) -> (i32, i32) {
    if value < 32768 {
        let depth = 32767 - value;
        ((32767 - ((depth * depth) >> 15)) << 1, 0)
    } else {
        let offset = (value - 32768) << 1;
        (65535 - offset, offset)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Envelope {
    segment: u32,
    phase: u32,
    increment: u32,
    start: i32,
    value: i32,
    gate_level: i32,
    rate_modulation: i32,
}

impl Envelope {
    fn tick(
        &mut self,
        excite: i32,
        trigger: bool,
        gate: bool,
        attack: i32,
        decay: i32,
        ar: bool,
    ) -> i32 {
        if trigger {
            self.start = if self.segment == 2 { 0 } else { self.value };
            self.segment = 0;
            self.phase = 0;
        } else {
            if gate {
                self.gate_level += (excite - self.gate_level) >> 8;
            }
            if self.phase < self.increment && self.segment < 2 {
                self.start = if self.segment == 0 { 32767 } else { 0 };
                self.segment += 1;
                self.phase = 0;
            }
        }
        let time = if self.segment == 0 { attack } else { decay };
        let mut inc = if self.segment == 2 || (ar && self.segment == 1 && gate) {
            0
        } else {
            dword(INCREMENTS, (time >> 8) as usize) as u32
        };
        let rate = if excite > THRESHOLD { excite } else { 0 };
        self.rate_modulation += (rate - self.rate_modulation) >> 12;
        inc = inc.wrapping_add((inc >> 7) * (self.rate_modulation >> 7) as u32);
        self.increment = inc;
        let end = if self.segment == 0 { 32767 } else { 0 };
        let table = if self.segment == 1 && !ar {
            ENV_EXPO
        } else {
            ENV_LINEAR
        };
        let i = (self.phase >> 24) as usize;
        let a = word(table, i);
        let f = ((self.phase >> 8) & 65535) as i32;
        let t = a + (((word(table, i + 1) - a) * f) >> 16);
        self.value = self.start + (((end - self.start) * (t >> 1)) >> 15);
        self.phase = self.phase.wrapping_add(inc);
        let compress = |x: i32| 32767 - (((32767 - x) * (32767 - x)) >> 15);
        let curved = compress(compress(self.value));
        let scaled = self.value + (((curved - self.value) * self.gate_level) >> 15);
        (scaled * (28672 + (self.gate_level >> 3))) >> 15
    }
}

enum Function {
    Envelope {
        attack: i32,
        decay: i32,
        ar: bool,
    },
    Vactrol {
        coefficients: Coefficients,
        plucked: bool,
    },
    Filter,
    Lorenz {
        rate: i32,
        channel_b: bool,
    },
}

struct Settings {
    function: Function,
    amount: i32,
    offset: i32,
}

impl Settings {
    fn new(mode: i32, shape: i32, amount: i32, linked_decay: Option<i32>, channel_b: bool) -> Self {
        let (mut depth, mut offset) = amount_offset(amount);
        let function = match mode {
            5 | 6 => {
                let (attack, decay) = if let Some(decay) = linked_decay {
                    (shape, decay)
                } else if shape < 32768 {
                    (0, 12288 + 13 * (shape >> 3))
                } else {
                    let attack = if shape < 49152 {
                        (shape - 32768) << 1
                    } else {
                        32768 - 5 * ((shape - 49152) >> 2)
                    };
                    (attack, 65535 - 3 * ((shape - 32768) >> 1))
                };
                Function::Envelope {
                    attack,
                    decay,
                    ar: mode == 6,
                }
            }
            7 | 8 => {
                let tail = 8192.min(65535 - offset).min(depth);
                depth -= tail;
                offset += tail;
                Function::Vactrol {
                    coefficients: Coefficients::new(shape, linked_decay, mode == 8),
                    plucked: mode == 8,
                }
            }
            9 => {
                let bipolar = amount - 32768;
                depth = bipolar.signum() * ((bipolar * bipolar) >> 15);
                offset = shape;
                Function::Filter
            }
            _ => {
                depth = (65535 - amount).min(32767);
                offset = amount.min(32767);
                Function::Lorenz {
                    rate: shape >> 8,
                    channel_b,
                }
            }
        };
        Self {
            function,
            amount: depth,
            offset,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lorenz {
    x: i32,
    y: i32,
    z: i32,
}

impl Lorenz {
    fn tick(&mut self, rate: i32, channel_b: bool) -> (i32, i32) {
        let (x, y, z) = (i64::from(self.x), i64::from(self.y), i64::from(self.z));
        let dt = i64::from(dword(LORENZ_RATE, rate.clamp(0, 256) as usize));
        self.x += ((dt * (10 * (y - x))) >> 24) as i32;
        self.y += ((dt * (((x * ((28 << 24) - z)) >> 24) - y)) >> 24) as i32;
        self.z += ((dt * (((x * y) >> 24) - ((44_739_242 * z) >> 24))) >> 24) as i32;
        let x = (self.x >> 14) + 32768;
        let z = self.z >> 14;
        if channel_b {
            (x, z)
        } else {
            (z, x)
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Processor {
    until_tick: f64,
    envelope: Envelope,
    vactrol: Vactrol,
    lorenz: Lorenz,
    mode: i32,
    amount: i32,
    offset: i32,
    pending_gate: i32,
    gain: u32,
    cutoff: u32,
    gate_high: u32,
    filter: Filter,
    filter_code: u32,
}

impl Processor {
    fn tick(&mut self, excite: i32, settings: &Settings) {
        self.amount += (settings.amount - self.amount) >> 8;
        self.offset += (settings.offset - self.offset) >> 8;
        let trigger = self.pending_gate != 0;
        let (gain, cutoff) = match settings.function {
            Function::Envelope { attack, decay, ar } => {
                let amplitude = self.envelope.tick(
                    excite,
                    trigger,
                    trigger || self.gate_high != 0,
                    attack,
                    decay,
                    ar,
                );
                (
                    (amplitude * ABOVE_UNITY) >> 15,
                    self.offset + ((amplitude * self.amount) >> 15),
                )
            }
            Function::Vactrol {
                ref coefficients,
                plucked,
            } => {
                let (gain, frequency) = self.vactrol.tick(
                    excite,
                    coefficients,
                    plucked,
                    trigger,
                    self.amount,
                    self.offset,
                );
                (
                    gain,
                    self.offset + (frequency.wrapping_mul(self.amount) >> 15),
                )
            }
            Function::Filter => (
                0,
                (self.offset + ((excite * self.amount) >> 14)).clamp(0, 65535),
            ),
            Function::Lorenz { rate, channel_b } => {
                let (vca, vcf) = self.lorenz.tick(rate + (excite >> 8), channel_b);
                (
                    (vca * self.offset) >> 15,
                    65535 + (((vcf - 65535) * self.amount) >> 15),
                )
            }
        };
        self.gain = u32::from(gain as u16);
        self.cutoff = u32::from(cutoff as u16);
    }
}

impl Unit for Processor {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for lane in 0..3 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(1) as i32;
        if mode != self.mode {
            // Alternate shapes reconfigure the running envelope or photocell.
            if !matches!((self.mode, mode), (5 | 6, 5 | 6) | (7 | 8, 7 | 8)) {
                self.envelope = Envelope {
                    segment: 2,
                    ..Envelope::zeroed()
                };
                self.vactrol = Vactrol::zeroed();
                self.lorenz = Lorenz {
                    x: 1_677_721,
                    y: 0,
                    z: 0,
                };
                self.amount = 0;
                self.offset = 0;
                self.pending_gate = 0;
                self.gate_high = 0;
                if !(5..=10).contains(&self.mode) {
                    self.until_tick = 0.;
                    self.filter_code = u32::MAX;
                    self.filter = Filter::zeroed();
                }
            }
            self.mode = mode;
        }
        if !(5..=10).contains(&mode) {
            ctx.outs.audio(0).fill(0.);
            ctx.outs.audio(1).fill(0.);
            ctx.outs.audio(2).fill(0.);
            return DoneAction::Nothing;
        }
        let pot = |v: f32| (v.clamp(0., 1.) * 65535.).round() as i32;
        let shape = pot(ctx.ins.control(2));
        let amount = pot(ctx.ins.control(3));
        let channel_b = ctx.ins.control(4) != 0.;
        let decay = ctx.ins.control(6);
        let settings = Settings::new(
            mode,
            shape,
            amount,
            (decay >= 0.).then(|| pot(decay)),
            channel_b,
        );
        let rate = ctx.audio.sample_rate.max(1.);
        for i in 0..ctx.outs.audio(0).len() {
            let excite = i32::from((inlet(ctx, 0, i) * 32768.) as i16);
            // Preserve sub-tick pulses and low gaps while keeping the original hysteresis.
            if matches!(mode, 5 | 6 | 8) {
                if self.gate_high == 0 && excite > THRESHOLD {
                    self.pending_gate = excite;
                    self.gate_high = 1;
                } else if excite < THRESHOLD / 2 {
                    self.gate_high = 0;
                }
            } else if mode == 7 && excite > THRESHOLD {
                // A brief positive pulse can also strike the continuous vactrol.
                self.pending_gate = excite;
            }
            while self.until_tick <= 0. {
                let input = if self.pending_gate != 0 && excite <= THRESHOLD {
                    self.pending_gate
                } else {
                    excite
                };
                self.tick(input, &settings);
                self.pending_gate = 0;
                self.until_tick += rate;
            }
            self.until_tick -= DETECTOR_RATE;
            let gain = self.gain as f32 / 32767.;
            let cutoff = self.cutoff as f32 / 65535.;
            if self.filter_code != self.cutoff {
                let frequency = 20. * 1000_f32.powf(cutoff);
                let angle = std::f32::consts::PI * (frequency / rate as f32).min(0.45);
                self.filter
                    .configure(angle.tan(), std::f32::consts::FRAC_1_SQRT_2);
                self.filter_code = self.cutoff;
            }
            let (_, filtered) = self.filter.tick(inlet(ctx, 5, i));
            ctx.outs.audio(0)[i] = gain;
            ctx.outs.audio(1)[i] = cutoff;
            ctx.outs.audio(2)[i] = if mode == 9 { filtered } else { filtered * gain };
        }
        DoneAction::Nothing
    }
}
