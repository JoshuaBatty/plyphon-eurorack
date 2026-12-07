//! Clouds' stereo short-time Fourier transform and spectral texture memory.
use crate::dsp::{filter::Filter, held_sample_width, lookup_pitch_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::{fft::FftTables, rate::Rate};
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

pub(super) const N: usize = 4096;
const HOP: usize = N / 4;
const RING: usize = N + HOP;
const BINS: usize = N / 2 - 16;
const WINDOW: &[u8; N * 4] = include_bytes!("tables/sine_window_4096.f32le");
const SINE: &[u8; 1281 * 4] = include_bytes!("tables/sin.f32le");
const ATAN: &[u8; 513 * 2] = include_bytes!("tables/atan.u16le");

fn word(data: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(data[4 * i..4 * i + 4].try_into().unwrap())
}
fn random(seed: &mut u32) -> i16 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 16) as i16
}

fn polar(x: f32, y: f32) -> (f32, u16) {
    let squared = x * x + y * y;
    if squared == 0. {
        return (0., 0);
    }
    let mut inv = f32::from_bits(0x5f3759df - (squared.to_bits() >> 1));
    inv *= 1.5 - (squared * 0.5 * inv * inv);
    let at = ((x.abs().min(y.abs()) * inv * 512. + 0.5) as usize).min(512);
    let mut angle = u16::from_le_bytes([ATAN[2 * at], ATAN[2 * at + 1]]);
    if y.abs() > x.abs() {
        angle = 16384 - angle;
    }
    if x.is_sign_negative() {
        angle = 32768u16.wrapping_sub(angle);
    }
    if y.is_sign_negative() {
        angle = angle.wrapping_neg();
    }
    (inv * squared, angle)
}

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
struct Channel {
    analysis: [i16; RING],
    synthesis: [i16; RING],
    magnitude: [[f32; BINS]; 2],
    phases: [u16; BINS],
    delta: [u16; BINS],
    glitch: u32,
}

struct Params {
    position: f32,
    warp: f32,
    pitch: f32,
    texture: f32,
    refresh: f32,
    randomization: i32,
    frozen: bool,
}

fn interpolate(source: &[f32], index: f32) -> f32 {
    let f = index.clamp(0., (source.len() - 2) as f32);
    let a = source[f as usize];
    a + (source[f as usize + 1] - a) * f.fract()
}

impl Channel {
    fn record(&mut self, i: usize, x: f32, p: &Params, seed: &mut u32) {
        let gain = [1. - p.position, p.position];
        if p.refresh < 0.5 {
            let threshold = (p.refresh * 2.).powi(2) * 65535.;
            if random(seed) as u16 > threshold as u16 {
                return;
            }
        }
        for (bank, g) in self.magnitude.iter_mut().zip(gain) {
            let previous = bank[i];
            bank[i] = if p.refresh >= 0.75 {
                let t = (2. * (p.refresh - 0.5) - 0.5) * 0.7 + 0.5;
                previous * (1. - g * (1. - t)) + x * (g * ((t - 0.5) * (t - 0.5) * 2. + 0.5))
            } else {
                let weight = if p.refresh >= 0.5 {
                    g * (1. - 2. * (p.refresh - 0.5))
                } else {
                    g
                };
                previous + (x - previous) * weight
            };
        }
    }

    fn transform(
        &mut self,
        packed: &mut [f32; N],
        temp: &mut [f32; N],
        p: &Params,
        gate: bool,
        seed: &mut u32,
    ) {
        let (mag, warped) = temp.split_at_mut(N / 2);
        for (i, x) in mag[..BINS].iter_mut().enumerate() {
            if !p.frozen {
                // The forward transform stores imaginary bins in the second half.
                let (m, angle) = if i == 0 {
                    (0., 0)
                } else {
                    polar(packed[i], packed[N / 2 + i])
                };
                self.delta[i] = angle.wrapping_sub(self.phases[i]);
                self.phases[i] = angle;
                self.record(i, m, p, seed);
            }
            let a = self.magnitude[0][i];
            *x = a + (self.magnitude[1][i] - a) * p.position;
        }
        mag[BINS..].fill(0.);
        const WARP: [[f32; 4]; 6] = [
            [10.5882, -14.8824, 5.29412, 0.],
            [-7.3333, 9., -1.79167, 0.125],
            [0., 0., 1., 0.],
            [0., 0.5, 0.5, 0.],
            [-7.3333, 9.5, -2.416667, 0.25],
            [-7.3333, 9.5, -2.416667, 0.25],
        ];
        let w = p.warp * 4.;
        let [a, b, c, d] = std::array::from_fn(|i| {
            WARP[w as usize][i] + (WARP[w as usize + 1][i] - WARP[w as usize][i]) * w.fract()
        });
        let mut f = 0.;
        warped.fill(0.);
        for out in &mut warped[1..BINS] {
            f += 1. / BINS as f32;
            *out = interpolate(mag, (d + f * (c + f * (b + a * f))) * BINS as f32);
        }
        if p.pitch == 1. {
            mag[..BINS].copy_from_slice(&warped[..BINS]);
        } else if p.pitch > 1. {
            let mut index = 1.;
            for x in &mut mag[1..BINS] {
                *x = interpolate(warped, index);
                index += 1. / p.pitch;
            }
        } else {
            mag.fill(0.);
            let mut index = 1f32;
            for &x in &warped[1..BINS] {
                mag[index as usize] += (1. - index.fract()) * x;
                mag[index as usize + 1] += index.fract() * x;
                index += p.pitch;
            }
        }
        let mag = &mut mag[..BINS];
        if gate {
            match self.glitch {
                0 => {
                    let mut held = 0.;
                    for x in mag.iter_mut() {
                        if random(seed) & 15 == 0 {
                            held = *x;
                        }
                        *x = held;
                        held *= 1.01;
                    }
                }
                1 => {
                    let factor = 1. + f32::from(random(seed) & 7) * 0.25;
                    let mut index = 0.;
                    for i in 0..BINS {
                        index += factor;
                        if index >= BINS as f32 {
                            index = 0.;
                        }
                        mag[i] = mag[index as usize];
                    }
                }
                2 => {
                    for gain in [0., 8.] {
                        let mut max = 0;
                        for i in 1..BINS {
                            if mag[i] > mag[max] {
                                max = i;
                            }
                        }
                        mag[max] *= gain;
                    }
                }
                _ => {
                    for (i, x) in mag.iter_mut().enumerate() {
                        if random(seed) & 15 == 0 {
                            *x *= i as f32 / 16.;
                        }
                    }
                }
            }
        }
        if p.texture <= 0.48 {
            let a = p.texture * 2.;
            let down = 0.5 * lookup_pitch_ratio(-108. * (1. - a * a)) / N as f32;
            for x in mag.iter_mut() {
                *x = (down * *x).trunc() * (1. / down);
            }
        } else if p.texture >= 0.52 {
            let norm = mag.iter().copied().fold(0., f32::max);
            let inv = 1. / (norm + 0.0001);
            for x in &mut mag[1..] {
                let t = *x * inv;
                let warped = 4. * t * (1. - t) * (1. - t) * (1. - t);
                *x = (t + (warped - t) * ((p.texture - 0.52) * 2.)) * norm;
            }
        }
        packed.fill(0.);
        for (i, &m) in mag.iter().enumerate() {
            let jitter = (i32::from(random(seed)) * p.randomization) >> 14;
            let angle = (self.phases[i].wrapping_add(jitter as u16) >> 6) as usize;
            self.phases[i] =
                self.phases[i].wrapping_add((f32::from(self.delta[i]) * p.pitch) as u32 as u16);
            if i > 0 {
                packed[2 * i] = m * word(SINE, angle + 256);
                packed[2 * i + 1] = -m * word(SINE, angle);
            }
        }
        if !gate {
            self.glitch = (random(seed) & 3) as u32;
        }
    }
}

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
struct Storage {
    channels: [Channel; 2],
    time: [f32; N],
    packed: [f32; N],
}

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
struct Spectral {
    remaining: f64,
    seed: u32,
    ptr: u32,
    gated: u16,
    previous_gate: u16,
    freeze_lp: f32,
    feedback: [[f32; 2]; 32],
    filters: [Filter; 2],
    held: [f32; 2],
}

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.input_rates.len() != 11 || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Spectral {
                seed: 0x21,
                ..Spectral::zeroed()
            },
            size_of::<Storage>(),
            align_of::<Storage>(),
        ))
    }
}

impl Storage {
    fn hop(&mut self, fft: &FftTables, ptr: usize, p: &Params, gate: bool, seed: &mut u32) {
        for ch in &mut self.channels {
            let start = (ptr + HOP) % RING;
            if !p.frozen {
                for (i, x) in self.time.iter_mut().enumerate() {
                    *x = word(WINDOW, i) * f32::from(ch.analysis[(start + i) % RING]);
                }
                super::analysis::forward(&mut self.time, &mut self.packed);
            }
            ch.transform(&mut self.packed, &mut self.time, p, gate, seed);
            fft.inverse(N, &self.packed, &mut self.time);
            for (i, &x) in self.time.iter().enumerate() {
                let out = &mut ch.synthesis[(start + i) % RING];
                let overlap = if i < N - HOP { i32::from(*out) } else { 0 };
                *out = ((x * word(WINDOW, i) * 0.5) as i32)
                    .saturating_add(overlap)
                    .clamp(-32768, 32767) as i16;
            }
        }
    }
}

impl Unit for Spectral {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let Some((left, right)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        let Some(s) = ctx.aux.cast_mut::<Storage>().first_mut() else {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        };
        if ctx.ins.control(3) < 0.5 {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        }
        let val = |i, lo, hi| {
            let x = ctx.ins.control(i);
            if x.is_finite() {
                x.clamp(lo, hi)
            } else {
                0.
            }
        };
        let density = val(7, 0., 80.) / 80.;
        let warp = val(6, 0., 1.) - 0.5;
        let d = density - 0.5;
        let phase = (d * (d * 4.2) - 0.05).clamp(0., 1.);
        let randomization = ((phase - 0.05) * 1.06).clamp(0., 1.);
        let p = Params {
            position: val(5, 0., 1.),
            warp: 4. * warp * warp * warp + 0.5,
            pitch: lookup_pitch_ratio(val(8, -36., 36.)),
            texture: val(9, 0., 1.),
            refresh: 0.01 + 0.99 * density,
            randomization: (randomization * randomization * 32768.) as i32,
            frozen: val(4, 0., 1.) >= 0.5,
        };
        let fb = val(10, 0., 1.);
        let freq = std::f32::consts::PI * ((20. + 100. * fb * fb) / 32000.);
        for filter in &mut self.filters {
            filter.configure(
                freq * (1. + freq * freq * (0.326 + 0.1823 * freq * freq)),
                1.,
            );
        }
        for (i, (l, r)) in left.iter_mut().zip(right).enumerate() {
            let at = |port| {
                ctx.ins
                    .audio(port)
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| ctx.ins.control(port))
            };
            let gate = u16::from(at(2) > 0.);
            if gate > self.previous_gate {
                self.gated = 1;
            }
            self.previous_gate = gate;
            let mut remaining = 32000.;
            let mut pair = [0.; 2];
            while remaining > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut remaining);
                if tick {
                    self.gated |= gate;
                    let ptr = self.ptr as usize;
                    if ptr.is_multiple_of(32) {
                        self.freeze_lp += 0.0005 * (f32::from(p.frozen) - self.freeze_lp);
                    }
                    let gain = fb * (1. - self.freeze_lp);
                    for (j, ch) in s.channels.iter_mut().enumerate() {
                        let input = at(j);
                        let x = if input.is_finite() {
                            input.clamp(-1., 1.)
                        } else {
                            0.
                        };
                        let old = self.filters[j].multimode(self.feedback[ptr % 32][j]).0;
                        let sum = x + gain * 1.4 * old;
                        let limited = sum * (27. + sum * sum) / (27. + 9. * sum * sum);
                        ch.analysis[ptr] = ((x + gain * (limited - x)) * 32768.) as i16;
                        self.held[j] = f32::from(ch.synthesis[ptr]) / 16384.;
                        self.feedback[ptr % 32][j] = self.held[j];
                    }
                    self.ptr = (self.ptr + 1) % RING as u32;
                    if (self.ptr as usize).is_multiple_of(HOP) {
                        s.hop(
                            ctx.fft,
                            self.ptr as usize,
                            &p,
                            self.gated != 0,
                            &mut self.seed,
                        );
                        self.gated = 0;
                    }
                }
                for (s, x) in pair.iter_mut().zip(self.held) {
                    *s += f64::from(x) * width;
                }
            }
            [*l, *r] = pair.map(|s| (s / 32000.) as f32);
        }
        DoneAction::Nothing
    }
}
