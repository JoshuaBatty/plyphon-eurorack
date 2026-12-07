//! Streams excitation processors, compressor detector and VCA response.

pub(crate) mod processor;
mod vactrol;

use crate::dsp::inlet;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const LOG2: &[u8; 257 * 4] = include_bytes!("tables/log2.u32le");
const UNITY: i32 = 32767;
const DETECTOR_RATE: f64 = 31089.;

struct Curve {
    threshold: i32,
    ratio: i32,
    makeup: i32,
    soft: bool,
    attack: i64,
    release: i64,
}

impl Curve {
    fn new(soft: bool, threshold: f32, amount: f32) -> Self {
        let pot = |v: f32| (v.clamp(0., 1.) * 65535.).round() as i32;
        let threshold = (-1280 + 5 * (pot(threshold) >> 8)) << 8;
        let amount = pot(amount);
        // Q31 detector coefficients from the original 31,089 Hz tables.
        let mut attack = if soft { 33375380 } else { 319034455 };
        let release = if soft { 989630 } else { 456656 };
        let (ratio, makeup) = if amount < 32768 {
            let i = (32767 - amount) >> 7;
            // The upstream table stores the reciprocal compression ratio in Q8.
            (256 * 65536 / (65536 + 24 * i * i), 0)
        } else {
            let makeup = (((amount - 32768) * (218453 >> 8)) >> 7).min(-threshold);
            let knee = threshold + makeup;
            if knee > -4096 {
                attack = 1_i64 << 31;
                (0, makeup)
            } else {
                (knee / (threshold >> 8), makeup)
            }
        };
        Self {
            threshold,
            ratio,
            makeup,
            soft,
            attack,
            release,
        }
    }

    fn gain_code(&self, energy: i64) -> i32 {
        let value = (energy as u32).max(1);
        let octave = 23 - value.leading_zeros() as i32;
        let normalized = if octave >= 0 {
            value >> octave
        } else {
            value << -octave
        };
        let index = (normalized as usize - 256) * 4;
        let log = i32::from_le_bytes(LOG2[index..index + 4].try_into().unwrap()) + (octave << 16);
        let above = ((log >> 1) - 15 * 65536 - self.threshold).max(0);
        let mut attenuation = above - ((above * self.ratio) >> 8);
        if self.soft && attenuation < 65535 {
            // Cubic knee table sampled at 1/256 intervals and interpolated in Q16.
            let knee = |i: i64| ((i * i * i * 65535) >> 24) as i32;
            let i = i64::from(attenuation >> 8);
            let a = knee(i);
            let curved = a + (((knee(i + 1) - a) * (attenuation & 255)) >> 8);
            attenuation += ((curved - attenuation) * ((65535 - attenuation) >> 1)) >> 15;
        }
        UNITY + (((self.makeup - attenuation) * 990) >> 16)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Compressor {
    until_tick: f64,
    side_detector: i64,
    detector: i64,
    code: i32,
    gain: f32,
}

impl Compressor {
    fn tick(&mut self, audio: f32, excite: f32, p: &Curve) {
        let square = |x: f32| i64::from((x * 32768.) as i16).pow(2);
        let mut energy = square(excite);
        let delta = energy - self.side_detector;
        self.side_detector += if delta > 0 {
            delta
        } else {
            (delta * 14174) >> 31
        };
        if self.side_detector < 1024 * 1024 {
            energy = square(audio);
        }
        let delta = energy - self.detector;
        let coefficient = if delta > 0 { p.attack } else { p.release };
        self.detector += (delta * coefficient) >> 31;
        let code = p.gain_code(self.detector);
        if code != self.code {
            self.code = code;
            // The exponential VCA changes 1.55 dB per 256 DAC steps.
            self.gain = 10_f32.powf((code - UNITY) as f32 * (1.55 / (256. * 20.)));
        }
    }
}

impl Unit for Compressor {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(1.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(2) as i32;
        if mode < 3 {
            *self = Self::zeroed();
            ctx.outs.audio(0).fill(1.);
        } else {
            let p = Curve::new(mode >= 4, ctx.ins.control(3), ctx.ins.control(4));
            let rate = ctx.audio.sample_rate.max(1.);
            for i in 0..ctx.outs.audio(0).len() {
                while self.until_tick <= 0. {
                    self.tick(inlet(ctx, 0, i), inlet(ctx, 1, i), &p);
                    self.until_tick += rate;
                }
                self.until_tick -= DETECTOR_RATE;
                ctx.outs.audio(0)[i] = self.gain;
            }
        }
        DoneAction::Nothing
    }
}
