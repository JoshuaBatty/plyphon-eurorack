//! Gate envelope and sampled, bowed and blown sources from Elements.

use super::particles::{word, Particles};
use crate::dsp::{filter::Filter, lookup_pitch_ratio, table};
use bytemuck::{Pod, Zeroable};

// The original voice generates each source in batches, advancing one shared RNG.
const N: usize = 16;
const ENV: &[u8; 3 * 258 * 4] = include_bytes!("tables/envelope.f32le");
const FILTER: &[u8; 4 * 257 * 4] = include_bytes!("tables/exciter-filter.f32le");
const ACCENT: &[u8; 2 * 257 * 4] = include_bytes!("tables/accent.f32le");
const HITS: &[u8; 128013 * 2] = include_bytes!("tables/strikes.i16le");
const AIR: &[u8; 40963 * 2] = include_bytes!("tables/air.i16le");
const BOUNDARY: [usize; 10] = [
    0, 17099, 20852, 30369, 63050, 85807, 95952, 106297, 117606, 128013,
];

pub(super) fn number(bytes: &[u8], index: usize) -> f32 {
    f32::from_le_bytes(bytes[4 * index..4 * index + 4].try_into().unwrap())
}
fn sample(bytes: &[u8], index: usize, fraction: f32) -> f32 {
    let at = |i: usize| {
        f32::from(i16::from_le_bytes(
            bytes[2 * i..2 * i + 2].try_into().unwrap(),
        ))
    };
    let a = at(index);
    a + (at(index + 1) - a) * fraction
}
fn random(seed: &mut u32) -> f32 {
    word(seed) as f32 / 4294967296.
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Envelope {
    stage: u32,
    start: f32,
    value: f32,
    phase: f32,
}
impl Envelope {
    fn advance(&mut self, shape: f32, high: bool, rise: bool, fall: bool) -> f32 {
        let (a, dr, s, gain) = if shape < 0.4 {
            let a = shape * 0.75 + 0.15;
            (a, a * 1.8, 0., 5. - shape * 10.)
        } else if shape < 0.6 {
            (0.45, 0.81, (shape - 0.4) * 5., 1.)
        } else {
            let a = (1. - shape) * 0.75 + 0.15;
            (a, a * 1.8, 1., 1.)
        };
        self.adsr(a, dr, s, [high, rise, fall]) * gain
    }

    pub(super) fn reset(&mut self) {
        self.stage = 3;
    }

    pub(super) fn adsr(&mut self, a: f32, dr: f32, s: f32, [high, rise, fall]: [bool; 3]) -> f32 {
        let levels = [0., 1., s, 0.];
        if rise {
            self.start = if self.stage == 3 { 0. } else { self.value };
            self.stage = 0;
            self.phase = 0.;
        } else if fall {
            self.start = self.value;
            self.stage = 2;
            self.phase = 0.;
        } else if self.phase >= 1. {
            self.stage = (self.stage + 1).min(3);
            self.start = levels[self.stage as usize];
            self.phase = 0.;
        }
        if self.stage == 3 {
            self.value = 0.;
            return 0.;
        }
        let stage = self.stage as usize;
        let curve = if stage == 0 { 2 } else { 1 };
        let t = table(&ENV[curve * 258 * 4..], self.phase * 256.);
        self.value = self.start + (levels[stage + 1] - self.start) * t;
        if !(high && stage == 2) {
            self.phase += table(ENV, [a, dr, dr][stage] * 256.);
        }
        self.value
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct AirMemory {
    tube: [f32; 2048],
    diffuser: [f32; 1024],
}

#[derive(Clone, Copy)]
pub(super) struct Knobs {
    pub bow: f32,
    pub blow: f32,
    pub strike: f32,
    pub model: u32,
    pub shape: f32,
    pub timbre: f32,
    pub signature: f32,
    pub envelope: f32,
    pub friction: f32,
    pub flow: f32,
    pub air: f32,
    pub strength: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Sources {
    particles: Particles,
    envelope: Envelope,
    bow_filter: Filter,
    strike_filter: Filter,
    bow: [f32; N],
    blow: [f32; N],
    strike: [f32; N],
    rng: u32,
    bow_state: f32,
    air_phase: u32,
    hit_phase: u32,
    plectrum: u32,
    damp: f32,
    mute: f32,
    tube_head: u32,
    tube_zero: f32,
    tube_pole: f32,
    diffuse_head: u32,
    envelope_value: f32,
    envelope_step: f32,
    accent: f32,
    accent_step: f32,
    cursor: u32,
    target: f32,
    pad: u32,
}
impl Sources {
    pub(super) fn string_noise(&mut self) -> f32 {
        2. * random(&mut self.rng) - 1.
    }

    pub(super) fn reset(&mut self) {
        *self = Self::zeroed();
        self.rng = 0x21;
        self.bow_state = 0.5;
        self.envelope.reset();
    }

    fn prepare(&mut self, k: Knobs, bright: f32, high: bool, rise: bool, fall: bool) {
        self.cursor = 0;
        self.target = self.envelope.advance(k.envelope, high, rise, fall);
        self.envelope_step = (self.target - self.envelope_value) / N as f32;
        self.accent_step = (k.strength * 256. - self.accent) / N as f32;
        let f = (k.friction * (0.4 + 0.6 * bright) * 256.) as usize;
        self.bow_filter
            .coefficients(number(FILTER, 257 + f), 2., number(FILTER, 3 * 257 + f));
        if rise {
            self.bow_state = 0.5;
        }
        let flow = 0.7 * 0.7 * 0.7 * 0.7;
        for v in &mut self.bow {
            let r = random(&mut self.rng);
            if r < 0.0001 + flow * 0.125 {
                self.bow_state = -self.bow_state;
            }
            *v = self
                .bow_filter
                .tick(self.bow_state + (r - 0.5 - self.bow_state) * flow)
                .1;
        }
        let start = ((k.flow * 32767.) as u32) << 17;
        let step = (131072. * lookup_pitch_ratio(72. * k.air - 60.)) as u32;
        for v in &mut self.blow {
            let i = (k.signature * 8192.) as usize + (self.air_phase >> 17) as usize;
            *v = sample(AIR, i, (self.air_phase & 0x1ffff) as f32 / 131072.) / 32768.;
            self.air_phase = self.air_phase.wrapping_add(step);
            if word(&mut self.rng) < (0.01_f32 * 4294967296.) as u32 {
                self.air_phase = start;
            }
        }
        self.prepare_strike(k, high, rise);
    }

    fn prepare_strike(&mut self, k: Knobs, high: bool, rise: bool) {
        let t = (k.timbre * 256.) as usize;
        let g = number(FILTER, 257 + t);
        let r = if k.model == 0 {
            number(FILTER, 2 * 257 + (k.shape * 256.) as usize)
        } else {
            2.
        };
        let h = if k.model == 0 {
            1. / (1. + r * g + g * g)
        } else {
            number(FILTER, 3 * 257 + t)
        };
        self.strike_filter.coefficients(g, r, h);
        let pulse = number(FILTER, t);
        let index = (1. - k.shape) * 8.;
        let first = (index as usize).min(7);
        let blend = index - first as f32;
        let inc = (65536. * lookup_pitch_ratio(72. * k.timbre - 36. + 7.)) as u32;
        if rise {
            if k.model == 1 || k.model == 4 {
                self.damp = 0.;
            }
            if k.model == 2 {
                self.plectrum = (4096. * k.shape * k.shape) as u32 + 64;
            }
            if k.model == 4 {
                self.hit_phase = 0;
            }
        }
        if !high && (k.model == 1 || k.model == 4) {
            self.damp = 1. - 0.95 * (1. - self.damp);
        }
        for (i, v) in self.strike.iter_mut().enumerate() {
            let x = match k.model {
                1 => {
                    if rise && i == 0 {
                        pulse
                    } else {
                        0.
                    }
                }
                2 => {
                    let mut x = if rise && i == 0 {
                        -pulse * (0.05 + k.signature * 0.2)
                    } else {
                        0.
                    };
                    if self.plectrum > 0 {
                        self.plectrum -= 1;
                        if self.plectrum == 0 {
                            x = pulse;
                        }
                        self.damp = 1. - 0.997 * (1. - self.damp);
                    } else {
                        self.damp *= 0.9;
                    }
                    x
                }
                3 => self.particles.tick_with_rng(
                    high,
                    rise && i == 0,
                    k.shape,
                    pulse,
                    32000.,
                    &mut self.rng,
                ),
                4 => {
                    let pos = (self.hit_phase >> 16) as usize;
                    let frac = (self.hit_phase & 65535) as f32 / 65536.;
                    let mut playing = false;
                    let [a, b] = [first, first + 1].map(|index| {
                        let base = BOUNDARY[index];
                        if base + pos + 1 < BOUNDARY[index + 1] {
                            playing = true;
                            sample(HITS, base + pos, frac)
                        } else {
                            0.
                        }
                    });
                    if playing {
                        self.hit_phase = self.hit_phase.wrapping_add(inc);
                    }
                    *v = (a + (b - a) * blend) / 65536.;
                    continue;
                }
                _ => random(&mut self.rng) - 0.5,
            };
            *v = self.strike_filter.tick(x).1;
        }
        self.mute = match k.model {
            1 => self.damp * (1. - k.shape),
            2 => self.damp * 0.5,
            4 => self.damp * (k.shape * 5. - 4.).max(0.),
            _ => 0.,
        };
    }

    // A fractional reed delay feeds four serial diffusion allpasses.
    fn air_path(
        &mut self,
        mem: &mut AirMemory,
        frequency: f32,
        damping: f32,
        level: f32,
        external: f32,
    ) -> f32 {
        let strength = (level * 1.5 - 1.).max(0.) * 2.;
        let env = self.target.min(1.);
        let hz = frequency / 32000.;
        let mut delay = 1. / hz;
        while delay >= 2048. {
            delay *= 0.5;
        }
        let n = self.tube_head as usize;
        let f = delay as usize;
        let a = mem.tube[(n + f) & 2047];
        let wave = a + (mem.tube[(n + f + 1) & 2047] - a) * (delay - f as f32);
        let grain = self.blow[self.cursor as usize];
        let breath = grain * (3.6 - damping * 1.8) + 0.8;
        let pressure = -0.95 * (wave * env + self.tube_zero) - breath;
        self.tube_zero = wave;
        let reed = pressure * -0.2 + 0.8;
        let outlet = (pressure * reed + breath).clamp(-5., 5.);
        mem.tube[n] = outlet * 0.5;
        self.tube_head = self.tube_head.wrapping_sub(1) & 2047;
        self.tube_pole +=
            (hz * (1. + strength * strength * 256.)).min(0.995) * (outlet - self.tube_pole);
        let mut x = (grain + (strength * 0.5) * env * self.tube_pole) * (level * 1.5).min(1.) * 0.4
            + external;
        self.diffuse_head = self.diffuse_head.wrapping_sub(1) & 1023;
        let mut base = self.diffuse_head as usize;
        for length in [126, 180, 269, 444] {
            let delayed = mem.diffuser[(base + length - 1) & 1023];
            let y = x + delayed * 0.625;
            mem.diffuser[base & 1023] = y;
            x = y * -0.625 + delayed;
            base += length + 1;
        }
        x
    }

    pub(super) fn sample(
        &mut self,
        mem: &mut AirMemory,
        k: Knobs,
        parameters: [f32; 3],
        gates: [bool; 3],
        external: [f32; 2],
    ) -> [f32; 4] {
        let [high, rise, fall] = gates;
        let [frequency, damping, bright] = parameters;
        if self.cursor == 0 || rise || fall {
            self.prepare(k, bright, high, rise, fall);
        }
        let i = self.cursor as usize;
        let blow = self.air_path(mem, frequency, damping, k.blow, external[1]);
        self.accent += self.accent_step;
        self.envelope_value += self.envelope_step;
        let strength = self.accent.clamp(0., 256.);
        let int = strength as usize;
        let accent =
            number(ACCENT, int) * number(ACCENT, 257 + ((strength - int as f32) * 256.) as usize);
        let bow = self.envelope_value * k.bow;
        let hit = self.strike[i] * accent;
        let raw_level = k.strike * 1.25;
        let drive = raw_level.min(1.) * 1.5;
        let bleed = (raw_level - 1.).max(0.) * 2.;
        let dry = self.bow[i] * bow * 0.125 * accent
            + blow * (self.envelope_value * accent)
            + hit * drive
            + external[0];
        let mute = self.mute * drive * 0.125 + (1. - bow) * k.bow * 0.0625;
        self.cursor = (self.cursor + 1) & 15;
        [dry * 0.5, bow, mute, bleed * hit]
    }
}
