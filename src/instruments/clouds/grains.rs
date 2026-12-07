//! Grain scheduling, envelope selection and stereo overlap at the recording clock.
use super::tape::Parameters;
use crate::dsp::lookup_pitch_ratio;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Grain {
    start: u32,
    phase: u32,
    step: u32,
    envelope: f32,
    increment: f32,
    smooth: f32,
    slope: f32,
    gains: [f32; 2],
    high: u32,
    pre_delay: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Grains {
    voices: [Grain; 64],
    seed: u32,
    gain: f32,
    hint: f32,
    phasor: f32,
    active: f32,
}

fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed as f32 / 4294967296.
}

fn interpolate(x: f32, f: impl Fn(f32) -> f32) -> f32 {
    let a = f(x.floor());
    a + (f(x.floor() + 1.) - a) * x.fract()
}

impl Grains {
    pub(super) fn render(
        &mut self,
        tape: &[[f32; 2]],
        head: usize,
        recorded: u32,
        p: &Parameters,
        out: &mut [[f32; 2]],
        trigger: bool,
    ) {
        if self.hint == 0. {
            self.hint = 1024.;
            self.gain = 1.;
            self.seed = 0x21;
        }
        let max = ((if p.mono { 40 } else { 32 }) * (if p.low { 23 } else { 16 })) >> 4;
        let mut available = [0; 64];
        let mut count = 0;
        for (i, g) in self.voices[..max].iter().enumerate() {
            if g.step == 0 {
                available[count] = i;
                count += 1;
            }
        }
        let overlap = ((p.density - 0.5).abs() - 0.03).max(0.) * 2.12;
        let target = max as f32 * (overlap * overlap * overlap);
        let probability = if p.density < 0.5 {
            -1.
        } else {
            self.phasor = -1000.;
            target / self.hint
        };
        let spacing = self.hint / target;
        let shape = (p.texture * 1.333).min(1.);
        let mut trigger = trigger;
        for i in 0..out.len() {
            self.phasor += 1.;
            let chance = random(&mut self.seed) < probability && target > self.active;
            if count == 0 || !(trigger || chance || self.phasor >= spacing) {
                continue;
            }
            count -= 1;
            let mut width = interpolate(p.size * 256., |i| (1024. * (i / 64.).exp2()).floor());
            let ratio = lookup_pitch_ratio(p.pitch);
            if ratio > 1. {
                width = width.min(tape.len() as f32 * 0.25 * lookup_pitch_ratio(-p.pitch));
            }
            let ahead = width * ratio;
            let delay = (p.position * (tape.len() as f32 - ahead - width) + ahead) as i32;
            let pan = 0.5 + p.spread * (random(&mut self.seed) - 0.5);
            let gains = if p.mono {
                let sine = |k: f32| (std::f32::consts::TAU * k / 1024.).sin();
                [
                    interpolate(256. * pan, sine),
                    interpolate(256. + 256. * pan, sine),
                ]
            } else {
                [(2. * (1. - pan)).min(1.), (2. * pan).min(1.)]
            };
            self.voices[available[count]] = Grain {
                start: (head as i32 - out.len() as i32 + i as i32 - delay)
                    .rem_euclid(tape.len() as i32) as u32,
                phase: 0,
                step: (ratio * 65536.) as u32,
                envelope: 0.,
                increment: 2. / ((width as u32 & !1) as f32),
                smooth: (2. * shape - 1.).max(0.),
                slope: if shape < 0.5 {
                    0.5 / (shape + 0.01)
                } else {
                    0.
                },
                gains,
                high: u32::from(count >= 3 * max / 4),
                pre_delay: i as u32,
            };
            self.hint += (width - self.hint) * 0.1;
            self.phasor = 0.;
            trigger = false;
        }
        out.fill([0.; 2]);
        for g in &mut self.voices[..max] {
            if g.step == 0 {
                continue;
            }
            for frame in &mut out[g.pre_delay as usize..] {
                let mut gain = g.envelope.min(2. - g.envelope);
                if g.smooth == 0. {
                    gain = (gain * g.slope).min(1.);
                } else if g.high != 0 {
                    let window = interpolate(gain * 4096., |i| {
                        0.5 - 0.5 * (std::f32::consts::PI * i / 4096.).cos()
                    });
                    gain += g.smooth * (window - gain);
                }
                g.envelope += g.increment;
                if g.envelope >= 2. {
                    g.step = 0;
                    break;
                }
                let at = (g.start + (g.phase >> 16)) as i32;
                let frac = (g.phase & 65535) as f32 / 65536.;
                let mut pair = if g.high != 0 {
                    super::read_hermite(tape, recorded, at, frac)
                } else {
                    let [a, b] = super::samples::<2>(tape, recorded, at);
                    std::array::from_fn(|ch| a[ch] + (b[ch] - a[ch]) * frac)
                };
                pair = pair.map(|x| x * gain);
                if p.mono {
                    for (sample, gain) in frame.iter_mut().zip(g.gains) {
                        *sample += pair[0] * gain;
                    }
                } else {
                    frame[0] += pair[0] * g.gains[0] + pair[1] * (1. - g.gains[1]);
                    frame[1] += pair[1] * g.gains[1] + pair[0] * (1. - g.gains[0]);
                }
                g.phase = g.phase.wrapping_add(g.step);
            }
            g.pre_delay = 0;
        }
        let delta = (max - count) as f32 - self.active;
        self.active += delta * if delta > 0. { 0.9 } else { 0.2 };
        let gain = if self.active > 2. {
            let squared = self.active - 1.;
            let mut inv = f32::from_bits(0x5f3759df - (squared.to_bits() >> 1));
            inv *= 1.5 - 0.5 * squared * inv * inv;
            inv
        } else {
            1.
        };
        let gain = gain * (1. + (2. * shape).min(1.) * overlap);
        for frame in out {
            self.gain += 0.01 * (gain - self.gain);
            for x in frame {
                *x *= self.gain;
            }
        }
    }
}
