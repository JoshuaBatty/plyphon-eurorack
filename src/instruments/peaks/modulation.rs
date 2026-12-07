//! Integer envelope and shapeable LFO at the native 48 kHz sample rate.

use super::pulses::random;
use super::tables::{interpolate_phase, DECAY, EXPO, SINE};
use crate::dsp::wave_1024;
use bytemuck::{Pod, Zeroable};

const QUARTIC: &[u8; 514] = include_bytes!("tables/quartic.u16le");
const RATE: &[u8; 1028] = include_bytes!("tables/lfo-increments.u32le");
const POWER: &[u8; 2050] = include_bytes!("tables/fold-power.i16le");
pub(super) const FOLD: &[u8; 2050] = include_bytes!("tables/fold-sine.i16le");
const COSINE: &[u8; 514] = include_bytes!("tables/raised-cosine.u16le");

fn word(table: &[u8; 1028], i: usize) -> u32 {
    u32::from_le_bytes(table[4 * i..][..4].try_into().unwrap())
}

pub(super) fn rate_increment(v: u32) -> u32 {
    let i = (v >> 8) as usize;
    let a = word(RATE, i);
    a + ((((word(RATE, i + 1) - a) >> 1) * (v & 255)) >> 7)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Envelope {
    stage: u32,
    phase: u32,
    increment: u32,
    start: i32,
    value: i32,
}

impl Envelope {
    pub(super) fn init(&mut self) {
        self.stage = 3;
    }
    pub(super) fn tick(&mut self, flags: u32, p: [u32; 4]) -> i32 {
        let levels = [0, 32767, (p[2] >> 1) as i32, 0];
        if flags & 2 != 0 {
            self.start = if self.stage == 3 { 0 } else { self.value };
            self.stage = 0;
            self.phase = 0;
        } else if flags & 4 != 0 {
            self.start = self.value;
            self.stage = 2;
            self.phase = 0;
        } else if self.phase < self.increment && self.stage < 3 {
            self.stage += 1;
            self.start = levels[self.stage as usize];
            self.phase = 0;
        }
        if self.stage == 3 {
            self.increment = 0;
            return 0;
        }
        let index = self.stage as usize;
        self.increment = if self.stage == 2 && flags & 1 != 0 {
            0
        } else {
            word(DECAY, ([p[0], p[1], p[3]][index] >> 8) as usize)
        };
        let curve = if index == 0 { QUARTIC } else { EXPO };
        let progress = (interpolate_phase(curve, self.phase) >> 1) as i32;
        self.value = self.start + (((levels[index + 1] - self.start) * progress) >> 15);
        self.phase = self.phase.wrapping_add(self.increment);
        self.value
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Predictor {
    history: [u32; 32],
    error: [i32; 9],
    periods: [i32; 9],
    write: u32,
}

impl Predictor {
    fn predict(&mut self, value: u32) -> u32 {
        let head = self.write as usize;
        self.history[head] = value;
        let mut best = 0;
        for i in 0..9 {
            let delta = (self.periods[i] - value as i32).abs() - self.error[i];
            self.error[i] += delta >> if delta > 0 { 1 } else { 3 };
            self.periods[i] = if i == 0 {
                (value as i32 + self.periods[i]) >> 1
            } else {
                self.history[(head + 33 - i) % 32] as i32
            };
            if self.error[i] < self.error[best] {
                best = i;
            }
        }
        self.write = (self.write + 1) % 32;
        self.periods[best] as u32
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Lfo {
    predictor: Predictor,
    phase: u32,
    increment: u32,
    period: u32,
    elapsed: u32,
    prior: i32,
    end_attack: u32,
    decay_factor: u32,
    attack_factor: u32,
    noise: [i32; 2],
}

impl Lfo {
    pub(super) fn init(&mut self) {
        self.elapsed = 8 * 48000;
        self.prior = 32767;
    }
    pub(super) fn tick(&mut self, flags: u32, p: [u32; 4], tap: bool, seed: &mut u32) -> i32 {
        if !tap {
            self.increment = rate_increment(p[0]);
        }
        self.elapsed = self.elapsed.saturating_add(1);
        if flags & 2 != 0 {
            let mut reset = true;
            if tap {
                if self.elapsed < 8 * 48000 {
                    let period = if self.elapsed < 1920 {
                        reset = false;
                        (3 * self.period + self.elapsed) >> 2
                    } else {
                        self.predictor.predict(self.elapsed)
                    };
                    if period != 0 && period != self.period {
                        self.period = period;
                        self.increment = u32::MAX / period;
                    }
                }
                self.elapsed = 0;
            }
            if reset {
                self.phase = ((p[3] as i32 - 32768) as u32) << 16;
            }
        }
        self.phase = self.phase.wrapping_add(self.increment);
        let phase = self.phase;
        let knob = p[2] as i32 - 32768;
        let sample = match (p[1] * 5) >> 16 {
            0 => {
                let sine = wave_1024(SINE, phase);
                let folded = if knob > 0 {
                    let gain = 2048 + ((knob * (65535 - 2048)) >> 15);
                    wave_1024(
                        FOLD,
                        (sine as u32)
                            .wrapping_mul(gain as u32)
                            .wrapping_add(1 << 31),
                    )
                } else {
                    let shifted = phase.wrapping_add(1 << 30);
                    let tri = if shifted < 1 << 31 {
                        shifted << 1
                    } else {
                        !(shifted << 1)
                    };
                    wave_1024(POWER, tri)
                };
                (sine + (((folded - sine).wrapping_mul(knob.abs())) >> 15)) as i16 as i32
            }
            1 => {
                if knob != self.prior {
                    let split = p[2];
                    self.decay_factor = if split <= 1 {
                        32768 << 12
                    } else {
                        (32768 << 12) / split
                    };
                    self.attack_factor = if split <= 1 {
                        1 << 11
                    } else {
                        (32768 << 12) / (65536 - split)
                    };
                    self.end_attack = split << 16;
                    self.prior = knob;
                }
                let shaped = if phase < self.end_attack {
                    (phase >> 12).wrapping_mul(self.decay_factor)
                } else {
                    ((phase - self.end_attack) >> 12)
                        .wrapping_mul(self.attack_factor)
                        .wrapping_add(1 << 31)
                };
                if shaped < 1 << 31 {
                    -32768 + (shaped >> 15) as i32
                } else {
                    32767 - (shaped >> 15) as i32
                }
            }
            2 => {
                let limit = self.increment.wrapping_mul(2);
                let t = p[2] << 16;
                let width = if t < limit {
                    limit
                } else if !t < limit {
                    !limit
                } else {
                    t
                };
                if phase < width {
                    32767
                } else {
                    -32767
                }
            }
            3 => {
                let levels = 2 + ((p[2] * 15) >> 16);
                let tri = if phase < 1 << 31 {
                    phase << 1
                } else {
                    !(phase << 1)
                };
                ((((tri >> 16) * levels) >> 16) * (65535 / (levels - 1))) as i32 - 32768
            }
            _ => {
                if phase < self.increment {
                    self.noise = [self.noise[1], i32::from(random(seed) as i16)];
                }
                let [a, b] = self.noise;
                let linear = a + (((b - a) * (phase >> 17) as i32) >> 15);
                if knob < 0 {
                    a + (((linear - a) * (knob + 32767)) >> 15)
                } else {
                    let raised = (interpolate_phase(COSINE, phase) >> 1) as i32;
                    let smooth = a + (((b - a) * raised) >> 15);
                    linear + (((smooth - linear) * knob) >> 15)
                }
            }
        };
        (i32::from(sample as i16) * (if tap { (p[0] >> 1) as i32 } else { 20480 })) >> 15
    }
}
