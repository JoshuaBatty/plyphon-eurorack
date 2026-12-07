//! Filtered, clocked, granular and particle noise generators.

use super::analog::shape_sample;
use super::digital::{cutoff, increment, sine, unsigned_wave, word, DRIVE};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 32;
const DAMP: &[u8] = include_bytes!("tables/damp.u16le");
const SCALE: &[u8] = include_bytes!("tables/scale.u16le");
const RES_F: &[u8] = include_bytes!("tables/resonance.u16le");
const RES_GAIN: &[u8] = include_bytes!("tables/res-gain.u16le");
const ENV: &[u8] = include_bytes!("tables/grain-env.u16le");
const ENV_RATE: &[u8] = include_bytes!("tables/grain-rates.u16le");

fn random(seed: &mut u32) -> u32 {
    crate::dsp::bipolar_noise(seed);
    *seed
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Resonator {
    history: [i32; 2],
    coefficient: i32,
    gain: i32,
}

impl Resonator {
    fn tune(&mut self, pitch: i32, q: u32, shift: u32) {
        let position = (pitch.clamp(0, 16383) as u32) << 17;
        self.gain = unsigned_wave(RES_GAIN, position);
        self.coefficient =
            ((unsigned_wave(RES_F, position) as u32).wrapping_mul(q) >> shift) as i32;
    }
    fn tick(&mut self, input: i32, decay: i32) -> i32 {
        let excitation = ((input.abs() * self.gain) >> 16) * input.signum();
        let out = (excitation + (self.history[0].wrapping_mul(self.coefficient) >> 15)
            - (self.history[1].wrapping_mul(decay) >> 15))
            .clamp(-32767, 32767);
        self.history = [out, self.history[0]];
        out
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Grain {
    phase: u32,
    step: u32,
    envelope: u32,
    envelope_step: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Noise {
    seed: u32,
    low: i32,
    band: i32,
    cutoff: i32,
    damp: i32,
    gains: [i32; 3],
    makeup: i32,
    peaks: [Resonator; 3],
    decay: i32,
    phase: u32,
    step: u32,
    cycle: u32,
    cycle_step: u32,
    clock_state: u32,
    clock_seed: u32,
    divider: u32,
    held: i32,
    previous: [i32; 2],
    grains: [Grain; 4],
    amplitude: u32,
    pitch: i32,
    color: i32,
    density: u32,
}

impl Noise {
    pub(super) fn start(&mut self) {
        self.seed = 33;
    }

    pub(super) fn update(
        &mut self,
        model: u32,
        pitch: i32,
        carrier: u32,
        timbre: i32,
        color: i32,
        strike: bool,
    ) {
        match model - FIRST {
            0 => {
                self.cutoff = cutoff(pitch);
                let pos = (timbre as u32) << 17;
                self.damp = unsigned_wave(DAMP, pos);
                let scale = unsigned_wave(SCALE, pos);
                self.makeup = if self.cutoff > scale {
                    scale * 32767 / self.cutoff
                } else {
                    32767
                };
                self.gains = if color < 16384 {
                    [16384 - color, color, 0]
                } else {
                    [0, 32767 - color, color - 16384]
                };
            }
            1 => {
                let q = (65240 + (timbre >> 7)) as u32;
                self.decay = ((q * q) >> 17) as i32;
                self.peaks[0].tune(pitch, q, 16);
                self.peaks[1].tune(pitch + ((color - 16384) >> 1), q, 16);
                self.makeup = 8191 - (timbre >> 2);
            }
            2 => {
                if (color - self.previous[1]).abs() > 64 {
                    self.previous[1] = color;
                }
                if (timbre - self.previous[0]).abs() > 16 {
                    self.previous[0] = timbre;
                }
                if strike {
                    self.clock_seed = random(&mut self.seed);
                }
                self.step = carrier;
                for _ in 0..3 {
                    if self.step < 1 << 31 {
                        self.step <<= 1;
                    }
                }
                self.cycle_step = increment(self.previous[0] - 16384, 96000.) << 1;
                self.divider = 65536 / (1 + (self.previous[1] as u32 >> 10)).max(2);
            }
            3 => {
                for grain in &mut self.grains {
                    if grain.envelope <= 1 << 24 && grain.envelope_step != 0 {
                        continue;
                    }
                    grain.envelope_step = 0;
                    if random(&mut self.seed) & 65535 < 0x4000 {
                        grain.envelope_step =
                            (u32::from(word(ENV_RATE, (timbre >> 7) as usize) as u16)) << 3;
                        grain.envelope = 0;
                        let variation =
                            (i32::from((random(&mut self.seed) >> 16) as i16) * color) >> 16;
                        let offset = (carrier >> 8)
                            .wrapping_mul((variation >> if variation < 0 { 8 } else { 7 }) as u32);
                        grain.step = carrier.wrapping_add(offset);
                    }
                }
            }
            _ => {
                self.density = (1024 + timbre) as u32;
                self.pitch = pitch;
                self.color = color;
            }
        }
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, sync: bool) -> i32 {
        match model - FIRST {
            0 => {
                let input = i32::from((random(&mut self.seed) >> 16) as i16) >> 1;
                let notch = input - (self.band.wrapping_mul(self.damp) >> 15);
                self.low =
                    (self.low + (self.cutoff.wrapping_mul(self.band) >> 15)).clamp(-32767, 32767);
                let high = notch - self.low;
                self.band = self.band.wrapping_add(self.cutoff.wrapping_mul(high) >> 15);
                let sum = [self.low, self.band, high]
                    .into_iter()
                    .zip(self.gains)
                    .map(|(v, g)| v.wrapping_mul(g) >> 14)
                    .sum::<i32>()
                    .clamp(-32767, 32767);
                shape_sample(DRIVE, ((sum * self.makeup) >> 15) + 32768)
            }
            1 => {
                if frame & 1 == 0 {
                    let input = i32::from((random(&mut self.seed) >> 16) as i16) >> 1;
                    let sum = self.peaks[0].tick(input, self.decay)
                        + self.peaks[1].tick(input, self.decay);
                    let out = (sum + ((sum * self.makeup) >> 13)).clamp(-32767, 32767);
                    self.held = shape_sample(DRIVE, out + 32768);
                }
                self.held
            }
            2 => {
                self.phase = if sync {
                    0
                } else {
                    self.phase.wrapping_add(self.step)
                };
                if self.phase < self.step {
                    random(&mut self.clock_state);
                    self.cycle = self.cycle.wrapping_add(self.cycle_step);
                    if self.cycle < self.cycle_step {
                        self.clock_state = self.clock_seed;
                        self.cycle = self.cycle_step;
                    }
                    let raw = self.clock_state & 65535;
                    self.held = i32::from((raw - raw % self.divider + (self.divider >> 1)) as i16);
                    self.phase = self.step;
                }
                self.held
            }
            3 => {
                let mut out = 0;
                for grain in &mut self.grains {
                    grain.phase = grain.phase.wrapping_add(grain.step);
                    grain.envelope = grain.envelope.wrapping_add(grain.envelope_step);
                    let level = i32::from(word(ENV, (grain.envelope >> 16) as usize) as u16);
                    out += (sine(grain.phase) * level) >> 17;
                }
                out.clamp(-32768, 32767)
            }
            _ => {
                if frame & 1 == 0 {
                    let noise = random(&mut self.seed);
                    if noise & 0x7fffff < self.density {
                        self.amplitude = 65535;
                        let a = (noise & 4095) as i32 - 2048;
                        let b = ((noise >> 15) & 8191) as i32 - 4096;
                        let detunes = [
                            ((3 * a * self.color) >> 17) + 0x600,
                            ((a * self.color) >> 15) + 0x980,
                            ((b * self.color) >> 16) + 0x790,
                        ];
                        for (filter, offset) in self.peaks.iter_mut().zip(detunes) {
                            filter.tune(self.pitch + offset, 32636, 15);
                        }
                    }
                    let input = (i32::from(noise as i16) * self.amplitude as i32) >> 16;
                    self.amplitude = (self.amplitude * 64763) >> 16;
                    self.held = self
                        .peaks
                        .iter_mut()
                        .map(|filter| filter.tick(input, 32506))
                        .sum::<i32>()
                        .clamp(-32767, 32767);
                }
                self.held
            }
        }
    }
}
