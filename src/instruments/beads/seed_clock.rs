//! Regular and randomized seed trains, or an external clock divider and skip probability.
use bytemuck::{Pod, Zeroable};

pub(super) fn uniform(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    *state as f32 * (1. / 4294967296.)
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct SeedClock {
    rate: f32,
    phase: f32,
    frequency: f32,
    target: f32,
    glide: f32,
    ratio: f32,
    elapsed: u32,
    timeout: u32,
    pulses: u32,
    previous_division: u32,
    audio_rate: u32,
    quantized: i32,
}

/// Elapsed fraction of a native sample and the stereo regularity of this seed.
pub(super) struct Seed {
    pub fraction: f32,
    pub regularity: f32,
}

impl SeedClock {
    pub(super) fn init(&mut self, rate: f32) {
        self.rate = rate;
        self.elapsed = (rate * 0.5) as u32;
        self.timeout = (rate * 4.) as u32;
        self.frequency = 1. / self.elapsed as f32;
        self.target = self.frequency;
        self.ratio = 1.;
        self.glide = 1.;
        self.previous_division = 1;
    }

    pub(super) fn tick(
        &mut self,
        mode: u32,
        hz: f32,
        sync: f32,
        gate: bool,
        rising: bool,
        rng: &mut u32,
    ) -> Option<Seed> {
        match mode {
            1 => {
                self.phase += self.frequency;
                if rising {
                    self.phase = 0.;
                    self.frequency = 1. / self.elapsed.max(1) as f32;
                    self.elapsed = 0;
                }
                self.elapsed = self.elapsed.saturating_add(1);
                self.phase = self.phase.min(1.);
                rising.then_some(Seed {
                    fraction: 0.,
                    regularity: 1. - (0.5 - 0.48) * 25.,
                })
            }
            2 | 3 => {
                let random = mode == 3;
                if !random {
                    self.ratio = 1.;
                }
                let f = (hz / self.rate * self.ratio).clamp(0., 0.25);
                if gate {
                    self.phase += f;
                }
                let fraction = if rising {
                    self.phase = 0.;
                    0.
                } else if gate && self.phase >= 1. && f > 0. {
                    self.phase -= 1.;
                    self.phase / f
                } else {
                    return None;
                };
                if random {
                    let x = 0.1 + 0.9 * uniform(rng);
                    self.ratio = 1. / (x * (1. + x * (0.5 + x * (0.3333 + x * 0.25))));
                }
                Some(Seed {
                    fraction,
                    regularity: f32::from(!random),
                })
            }
            _ => self.sync(sync, rising, rng),
        }
    }

    fn sync(&mut self, sync: f32, rising: bool, rng: &mut u32) -> Option<Seed> {
        let division = if sync < 0.48 {
            let x = sync * 2.15 * 8. - 0.5;
            self.quantized =
                ((x + if x > self.quantized as f32 {
                    -0.075
                } else {
                    0.075
                } + 0.5) as i32)
                    .clamp(0, 7);
            [1, 2, 3, 4, 6, 8, 12, 16][self.quantized as usize]
        } else {
            1
        };
        let p = if sync < 0.48 {
            1.01
        } else {
            ((sync - 0.52) * 2.15).max(0.)
        };
        let probability = p * p;
        self.frequency += self.glide * (self.target - self.frequency);
        self.phase += self.frequency;
        let mut accepted = false;
        if rising {
            if self.elapsed >= self.timeout {
                self.pulses = 0;
                self.phase = 0.;
            }
            self.timeout = ((self.rate * 4.) as u32).max(self.elapsed.saturating_mul(4));
            self.audio_rate = u32::from(
                self.elapsed < (self.rate / 48.) as u32 + 8 * self.audio_rate && probability >= 1.,
            );
            accepted = uniform(rng) < probability && self.pulses.is_multiple_of(division);
            if accepted {
                let f = 1. / self.elapsed.max(1) as f32;
                self.target = if probability >= 1. {
                    f / division as f32
                } else {
                    f * probability
                };
                if self.audio_rate != 0 {
                    let no_glide = division != self.previous_division
                        || self.target > (1.02 + 2. * f) * self.frequency
                        || self.target < (0.98 - 2. * f) * self.frequency;
                    self.glide = if no_glide {
                        1.
                    } else {
                        self.elapsed as f32 * (1. / self.rate)
                    };
                    self.previous_division = division;
                } else {
                    self.phase = 0.;
                    self.glide = 1.;
                }
            } else if probability < 1. {
                self.target *= 1. - probability;
            }
            self.pulses = (self.pulses + 1) % 48;
            self.elapsed = 0;
        }
        self.elapsed = self.elapsed.saturating_add(1);
        let fraction = if self.audio_rate != 0 {
            if self.phase < 1. {
                return None;
            }
            self.phase -= 1.;
            self.phase / self.frequency
        } else {
            self.phase = self.phase.min(1.);
            if !accepted {
                return None;
            }
            0.
        };
        Some(Seed {
            fraction,
            regularity: f32::from(probability >= 1.),
        })
    }
}
