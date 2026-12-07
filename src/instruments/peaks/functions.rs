//! Software gate processors on the Peaks sample and control clocks.

use super::modulation::{Envelope, Lfo};
use super::pulses::{lookup, PulseShaper, Randomizer};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const GRAVITY: &[u8; 514] = include_bytes!("tables/gravity.u16le");
const NATIVE_RATE: f64 = 48000.;
const RISING: u32 = 2;
const AUX_RISING: u32 = 32;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ball {
    position: i32,
    velocity: i32,
}

impl Ball {
    fn tick(&mut self, edge: bool, p: [u32; 4]) -> i32 {
        if edge {
            self.position = (p[2] as i32) << 14;
            self.velocity = (p[3] as i32 - 32768) << 4;
        }
        self.velocity -= i32::from(lookup(GRAVITY, p[0]));
        self.position += self.velocity;
        if !(0..=32767 << 15).contains(&self.position) {
            self.position = self.position.clamp(0, 32767 << 15);
            let loss = 4095 - (((65535 - p[1]).pow(2) >> 20) as i32);
            self.velocity = -(self.velocity >> 12) * loss;
        }
        self.position >> 15
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Functions {
    time: f64,
    shaper: PulseShaper,
    randomizer: Randomizer,
    ball: Ball,
    envelope: Envelope,
    lfo: Lfo,
    radio: super::radio::Radio,
    seed: u32,
    model: u32,
    high: u32,
    pending: u32,
    step: u16,
    reset: u16,
    output: i32,
}

impl Functions {
    fn next(&mut self, flags: u32, p: [u32; 4]) -> i32 {
        let edge = flags & RISING != 0;
        match self.model {
            8 => self.shaper.tick(edge, p),
            9 => self.randomizer.tick(edge, p, &mut self.seed),
            10 => self.ball.tick(edge, p),
            11 => {
                if edge {
                    self.step = if self.reset != 0 {
                        0
                    } else {
                        (self.step + 1) % 4
                    };
                    self.reset = 0;
                }
                if flags & AUX_RISING != 0 {
                    self.reset = 1;
                }
                ((p[self.step as usize] as i32 - 32768) * 40960) >> 16
            }
            12 => self.envelope.tick(flags, p),
            13 | 14 => self.lfo.tick(flags, p, self.model == 14, &mut self.seed),
            15 | 16 => self.radio.tick(flags, p, &mut self.seed, self.model == 16),
            _ => 0,
        }
    }
}

impl Unit for Functions {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = ctx.ins.control(5).round() as u32;
        if model != self.model {
            *self = Self {
                model,
                seed: ctx.ins.control(6) as u32,
                high: self.high,
                ..Self::zeroed()
            };
            self.randomizer.reset();
            self.envelope.init();
            self.lfo.init();
        }
        let gates = ctx.ins.audio(0);
        let aux = ctx.ins.audio(7);
        let dc = [ctx.ins.control(0), ctx.ins.control(7)];
        let knobs = super::words(ctx);
        let rate = ctx.audio.sample_rate.max(1.);
        let clock = if matches!(model, 8 | 9) {
            NATIVE_RATE / 4.
        } else {
            NATIVE_RATE
        };
        for (i, out) in ctx.outs.audio(0).iter_mut().enumerate() {
            let high = u32::from(gates.get(i).copied().unwrap_or(dc[0]) > 0.)
                | (u32::from(aux.get(i).copied().unwrap_or(dc[1]) > 0.) << 4);
            self.pending |= ((!self.high & high) << 1) | ((self.high & !high) << 2);
            self.high = high;
            if model < 8 {
                self.pending = 0;
                *out = 0.;
                continue;
            }
            let mut left = clock;
            let mut sum = 0.;
            while left > 0. {
                let (advance, width) =
                    crate::dsp::held_sample_width(&mut self.time, rate, &mut left);
                if advance {
                    self.output = self.next(self.pending | self.high, knobs);
                    self.pending = 0;
                }
                sum += width * f64::from(self.output);
            }
            *out = (sum / (clock * 32768.)) as f32;
        }
        DoneAction::Nothing
    }
}
