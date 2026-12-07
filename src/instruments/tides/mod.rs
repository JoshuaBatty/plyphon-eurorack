//! The original Tides two-pole output filters and wavefolders.

mod audio;
pub(crate) mod generator;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const CUTOFF: &[u8; 513 * 2] = include_bytes!("tables/cutoff.u16le");
const UNI_FOLD: &[u8; 1025 * 2] = include_bytes!("tables/unipolar-fold.i16le");
const BI_FOLD: &[u8; 1025 * 2] = include_bytes!("tables/bipolar-fold.i16le");
const NATIVE_RATE: f64 = 48000.;

fn cutoff(pitch: i32, smoothness: i32) -> i32 {
    let span = 36 << 7;
    let note = if smoothness >= 0 {
        256 << 7
    } else if smoothness > -16384 {
        let start = pitch + span;
        start + ((((256 << 7) - start) * (smoothness + 16384)) >> 14)
    } else {
        pitch - span + (((2 * span) * (smoothness + 32768)) >> 14)
    };
    let position = (note + 32768).clamp(0, 65536) as usize;
    let index = position >> 7;
    let at = |i: usize| i32::from(u16::from_le_bytes([CUTOFF[2 * i], CUTOFF[2 * i + 1]]));
    let a = at(index);
    a + (((at((index + 1).min(512)) - a) * (position & 127) as i32) >> 7)
}

// The audio-rate generator reduces fold drive at high pitches and sharp shapes.
fn attenuation(pitch: i32, slope: i32, shape: i32, smoothness: i32) -> i32 {
    // Below MIDI note zero use the full drive of the control-rate generator.
    if pitch < 0 {
        return 32767;
    }
    let pitch = pitch + (12 << 7);
    let magnitude = |x: i32| if x < 0 { !x } else { x };
    let slope = magnitude(slope);
    let shape = magnitude(shape);
    let product = |a: i32, b: i32| (a * b) >> 16;
    let terms = [
        (-76, smoothness),
        (-30, shape),
        (-102, slope),
        (-664, pitch),
        (31, product(smoothness, shape)),
        (12, product(smoothness, slope)),
        (14, product(shape, slope)),
        (219, product(pitch, smoothness)),
        (50, product(pitch, shape)),
        (425, product(pitch, slope)),
        (13, product(smoothness, smoothness)),
        (1, product(shape, shape)),
        (-11, product(slope, slope)),
        (776, product(pitch, pitch)),
    ];
    terms
        .into_iter()
        .fold(252059, |sum, (factor, value)| sum + ((factor * value) >> 5))
        .clamp(0, 32767)
}

fn filter(state: &mut [i32; 2], sample: i32, coefficient: i32) -> i32 {
    state[0] += (coefficient * (sample - state[0])) >> 15;
    state[1] += (coefficient * (state[0] - state[1])) >> 15;
    state[1]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct OutputStage {
    remaining: f64,
    unipolar: [i32; 2],
    bipolar: [i32; 2],
    held: [i32; 2],
}

impl Unit for OutputStage {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.control(6) < 0.5 {
            *self = Self::zeroed();
            return self.init(ctx);
        }
        let frequency = ctx.ins.control(2).clamp(0.02, 4000.);
        let pitch = ((69. + 12. * (f64::from(frequency) / 440.).log2()) * 128.).round() as i32;
        let control =
            |i| ((ctx.ins.control(i).clamp(0., 1.) * 65536.).round() as i32 - 32768).min(32767);
        let smoothness = control(5);
        let coefficient = cutoff(pitch, smoothness);
        let balance = if smoothness > 0 {
            (smoothness * attenuation(pitch, control(3), control(4), smoothness)) >> 15
        } else {
            0
        };
        let gain = 2048 + ((balance * (32767 - 1024)) >> 14);
        let uni = ctx.ins.audio(0);
        let bi = ctx.ins.audio(1);
        let uni_dc = ctx.ins.control(0);
        let bi_dc = ctx.ins.control(1);
        let rate = ctx.audio.sample_rate.max(1.);
        let Some((out_uni, out_bi)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        for i in 0..out_uni.len() {
            let mut left = NATIVE_RATE;
            let mut sum = [0.; 2];
            while left > 0. {
                let (tick, width) =
                    crate::dsp::held_sample_width(&mut self.remaining, rate, &mut left);
                if tick {
                    let u = uni.get(i).copied().unwrap_or(uni_dc);
                    let b = bi.get(i).copied().unwrap_or(bi_dc);
                    let u = (u.clamp(0., 1.) * 32767.).round() as i32;
                    let b = ((b.clamp(-1., 1.) * 32768.).round() as i32).min(32767);
                    self.apply(u, b, coefficient, gain, balance);
                }
                sum[0] += f64::from(self.held[0]) * width;
                sum[1] += f64::from(self.held[1]) * width;
            }
            out_uni[i] = (sum[0] / (NATIVE_RATE * 65535.)) as f32;
            out_bi[i] = (sum[1] / (NATIVE_RATE * 32768.)) as f32;
        }
        DoneAction::Nothing
    }
}

impl OutputStage {
    fn apply(&mut self, u: i32, b: i32, coefficient: i32, gain: i32, balance: i32) {
        let u = filter(&mut self.unipolar, u, coefficient) << 1;
        let b = filter(&mut self.bipolar, b, coefficient);
        let uf = crate::dsp::wave_1024(UNI_FOLD, (u as u32).wrapping_mul(gain as u32)) << 1;
        let bf = crate::dsp::wave_1024(
            BI_FOLD,
            (b as u32).wrapping_mul(gain as u32).wrapping_add(1 << 31),
        );
        self.held = [
            u + (((uf - u) * balance) >> 15),
            b + (((bf - b) * balance) >> 15),
        ];
    }
}
