//! Warps' twenty-band analysis and synthesis at 8, 32 and 96 kHz.
use crate::dsp::{held_sample_width, inlet, lookup_pitch_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const N: usize = 60;
const TABLE: &[u8; 224 * 4] = include_bytes!("tables/vocoder.f32le");
const WORDS: [f32; 224] = {
    let mut words = [0.; 224];
    let mut i = 0;
    while i < words.len() {
        let j = i * 4;
        words[i] = f32::from_le_bytes([TABLE[j], TABLE[j + 1], TABLE[j + 2], TABLE[j + 3]]);
        i += 1;
    }
    words
};

fn coeff(i: usize) -> &'static [f32] {
    &WORDS[i * 7..i * 7 + 7]
}

// Each FIR is symmetric. The synthesis filters interpolate one polyphase at a time.
fn fir(history: &[f32], start: usize, length: usize, phase: usize, stride: usize) -> f32 {
    (phase..length)
        .step_by(stride)
        .enumerate()
        .rev()
        .fold(0., |sum, (i, k)| {
            history[i] * WORDS[start + k.min(length - 1 - k)] + sum
        })
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Analysis {
    history: [[f32; 48]; 2],
    stages: [[[f32; 3]; 4]; 20],
}

impl Analysis {
    fn bands(&mut self, input: &[f32; N]) -> [[f32; N]; 20] {
        let mut sources = [[0.; N]; 3];
        sources[0] = *input;
        for (g, (factor, length, start)) in [(3, 36, 140), (4, 48, 176)].into_iter().enumerate() {
            let count = if g == 0 { N } else { N / 3 };
            let h = &mut self.history[g][..length];
            for j in 0..count / factor {
                h.rotate_right(factor);
                for k in 0..factor {
                    h[factor - 1 - k] = sources[g][j * factor + k];
                }
                sources[g + 1][j] = fir(h, start, length, 0, 1);
            }
        }
        std::array::from_fn(|i| {
            let c = coeff(i);
            let factor = c[0] as usize;
            let group = match factor {
                12 => 2,
                3 => 1,
                _ => 0,
            };
            let mut band = [0.; N];
            for (out, &input) in band[..N / factor].iter_mut().zip(&sources[group]) {
                let mut x = input;
                for (j, [lp, bp, prev]) in self.stages[i].iter_mut().enumerate() {
                    let f = c[3 + (j / 2) * 2];
                    let fq = c[4 + (j / 2) * 2];
                    *lp += f * *bp;
                    *bp += -fq * *bp - f * *lp + x;
                    let prev_in = *prev;
                    *prev = x;
                    x = match i {
                        0 => *lp * f,
                        19 => x - *lp * f - *bp * fq,
                        _ => {
                            *bp += prev_in;
                            *bp * fq
                        }
                    };
                }
                *out = x * c[2];
            }
            band
        })
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Vocoder {
    remaining: f64,
    modulator: Analysis,
    carrier: Analysis,
    input: [[f32; N]; 2],
    output: [f32; N],
    up: [[f32; 12]; 2],
    delays: [f32; 512],
    heads: [u32; 20],
    envelope: [f32; 20],
    peak: [f32; 20],
    gains: [[f32; 2]; 20],
    limiter: f32,
    cursor: u32,
    held: f32,
    padding: u32,
}

impl Vocoder {
    pub(super) fn render(
        &mut self,
        modulator: [f32; N],
        carrier: [f32; N],
        release: f32,
        shift: f32,
    ) -> [f32; N] {
        self.input = [modulator, carrier];
        self.block(release, shift);
        self.output
    }

    pub(super) fn reset(&mut self) {
        self.limiter = 0.5;
    }

    fn block(&mut self, release: f32, shift: f32) {
        let modulator = self.modulator.bands(&self.input[0]);
        let mut carrier = self.carrier.bands(&self.input[1]);
        let mut f = 80. * lookup_pitch_ratio(-72. * release);
        let mut blend = 2. * (shift - 0.5).abs();
        blend *= 2. - blend;
        blend *= 2. - blend;
        let increment = 4. * lookup_pitch_ratio(-48. * shift);
        let mut source: f32 = 0.;
        let peak = self.peak;
        let mut offset = 0;
        let mut sums = [[0.; N]; 3];
        for i in 0..20 {
            let c = coeff(i);
            let factor = c[0] as usize;
            let len = N / factor;
            let group = match factor {
                12 => 0,
                3 => 1,
                _ => 2,
            };
            let attack = if release > 0.995 {
                0.
            } else {
                f / (96000. / factor as f32)
            };
            f *= 1.2599;
            let at = source.min(18.9999);
            let a = peak[at as usize];
            let mut level = a + (peak[at as usize + 1] - a) * at.fract();
            if source >= 18.9999 {
                level *= 1. / (1. + (source - 18.9999));
            }
            source += increment;
            let target = [1. - blend, level * blend];
            let mut gain = self.gains[i];
            let step: [f32; 2] = std::array::from_fn(|k| (target[k] - gain[k]) * (1. / len as f32));
            self.gains[i] = target;
            let converter_delay = [144, 24, 0][group];
            let compensation =
                256i32 - c[1] as i32 * factor as i32 - converter_delay - factor as i32 / 2;
            let size = compensation.max(0) as usize / factor + 1;
            let mut highest: f32 = 0.;
            for j in 0..len {
                let env = &mut self.envelope[i];
                let error = (modulator[i][j] * 20f32.sqrt()).abs() - *env;
                *env += if error > 0. {
                    attack * 2.
                } else {
                    attack * 0.5
                } * error;
                highest = highest.max(*env);
                carrier[i][j] *= gain[1] + gain[0] * *env;
                for k in 0..2 {
                    gain[k] += step[k];
                }
                let head = &mut self.heads[i];
                self.delays[offset + *head as usize] = carrier[i][j];
                *head = (*head + 1) % size as u32;
                sums[group][j] += self.delays[offset + *head as usize];
            }
            offset += size;
            let delta = highest - self.peak[i];
            self.peak[i] += if delta > 0. { 0.5 } else { 0.1 } * delta;
            if i == 12 || i == 18 {
                let (factor, length, start) = if i == 12 { (4, 48, 200) } else { (3, 36, 158) };
                for j in 0..len {
                    let h = &mut self.up[group];
                    h.rotate_right(1);
                    h[0] = sums[group][j];
                    for k in 0..factor {
                        sums[group + 1][j * factor + k] = fir(h, start, length, k, factor);
                    }
                }
            }
        }
        for (out, x) in self.output.iter_mut().zip(sums[2]) {
            let s = x * 1.4;
            let error = s.abs() - self.limiter;
            self.limiter += (if error > 0. { 0.05 } else { 0.00002 }) * error;
            let x = s * (1. / self.limiter).min(1.) * 0.8;
            *out = x * (27. + x * x) / (27. + 9. * x * x);
        }
    }
}

impl Unit for Vocoder {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.reset();
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let release = ctx.ins.control(2);
        if !release.is_finite() || release < 0. {
            ctx.outs.audio(0).fill(0.);
            return DoneAction::Nothing;
        }
        let release = release.min(1.);
        let release = release * (2. - release);
        let shift = ctx.ins.control(3);
        let shift = if shift.is_finite() {
            shift.clamp(0., 1.)
        } else {
            0.5
        };
        for i in 0..ctx.outs.audio(0).len() {
            let pair = [inlet(ctx, 0, i), inlet(ctx, 1, i)].map(|x| {
                if x.is_finite() {
                    x.clamp(-1., 1.)
                } else {
                    0.
                }
            });
            let mut left = 96000.;
            let mut sum = 0.;
            while left > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut left);
                if tick {
                    let idx = self.cursor as usize;
                    self.held = self.output[idx];
                    self.input[0][idx] = pair[0];
                    self.input[1][idx] = pair[1];
                    self.cursor += 1;
                    if self.cursor == N as u32 {
                        self.block(release, shift);
                        self.cursor = 0;
                    }
                }
                sum += f64::from(self.held) * width;
            }
            ctx.outs.audio(0)[i] = (sum / 96000.) as f32;
        }
        DoneAction::Nothing
    }
}
