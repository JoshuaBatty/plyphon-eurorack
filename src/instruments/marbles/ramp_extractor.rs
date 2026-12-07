//! External clock phase recovery from pulse widths, periodicity and timing history.

use bytemuck::{Pod, Zeroable};

const HISTORY: usize = 16;
const PREDICTORS: usize = 12; // Fast moving average, hash and ten candidate periods.

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Pulse {
    high: u32,
    duration: u32,
    bucket: u32,
    width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct RampExtractor {
    history: [Pulse; HISTORY],
    hashes: [f32; 256],
    periods: [f32; PREDICTORS],
    scores: [f32; PREDICTORS],
    current: u32,
    next_bucket: f32,
    width: f32,
    phase: f32,
    frequency: f32,
    limit: f32,
    catch_up: f32,
    target: f32,
    smoothing: f32,
    ratio: f32,
    next_ratio: f32,
    next_limit: f32,
    countdown: u32,
    timeout: u32,
    fast_cycles: u32,
    fast_threshold: f32,
    reset_pending: u32,
}

impl RampExtractor {
    pub(super) fn start(&mut self, sr: f32) {
        *self = Self::zeroed();
        let initial_period = sr * 0.125;
        self.history.fill(Pulse {
            high: (initial_period * 0.5) as u32,
            duration: initial_period as u32,
            bucket: 1,
            width: 0.5,
        });
        self.periods.fill(initial_period);
        self.next_bucket = sr * 0.0015;
        self.frequency = 3.2 / sr;
        self.target = self.frequency;
        self.smoothing = 0.5;
        self.limit = 0.999;
        self.next_limit = self.limit;
        self.ratio = 1.0;
        self.next_ratio = 1.0;
        self.countdown = 1;
        self.timeout = (sr * 3.0) as u32;
        self.fast_threshold = sr / 100.0;
    }

    fn predict(&mut self) -> f32 {
        let i = self.current as usize;
        let period = self.history[i].duration as f32;
        let bucket = |back: usize| self.history[(i + HISTORY - back) % HISTORY].bucket;
        let old_hash = ((bucket(1) + 17 * bucket(2)) % 256) as usize;
        self.hashes[old_hash] += 0.5 * (period - self.hashes[old_hash]);
        let next_hash = ((bucket(0) + 17 * bucket(1)) % 256) as usize;
        let mut best = 0;
        for j in 0..PREDICTORS {
            let error = (self.periods[j] - period) / (period + 0.01);
            let accuracy = 1.0 / (1.0 + 100.0 * error * error);
            self.scores[j] +=
                (accuracy - self.scores[j]) * if accuracy > self.scores[j] { 0.1 } else { 0.5 };
            self.periods[j] = match j {
                0 => self.periods[0] + 0.5 * (period - self.periods[0]),
                1 if self.hashes[next_hash] == 0.0 => period,
                1 => self.hashes[next_hash],
                _ => self.history[(i + HISTORY + 2 - j) % HISTORY].duration as f32,
            };
            if self.scores[j] >= self.scores[best] {
                best = j;
            }
        }
        self.periods[best]
    }

    fn rising<const COMPLETE_RAMP: bool>(
        &mut self,
        sr: f32,
        max_frequency: f32,
        numerator: u32,
        denominator: u32,
    ) -> bool {
        let i = self.current as usize;
        let p = self.history[i];
        let ratio = numerator as f32 / denominator as f32;
        let restarted = p.duration >= self.timeout;
        if restarted {
            self.catch_up = 0.0;
            self.phase = 0.0;
            self.countdown = denominator;
            self.timeout = p.duration.saturating_mul(4);
        } else {
            if self.reset_pending != 0 {
                self.countdown = 1;
                self.reset_pending = 0;
            }
            let period = p.duration.max(1) as f32;
            if period <= self.fast_threshold {
                self.fast_cycles = (self.fast_cycles + 1).min(3);
                self.fast_threshold = sr / 100.0 * 1.1;
            } else {
                self.fast_cycles = 0;
                self.fast_threshold = sr / 100.0;
            }
            if self.fast_cycles == 3 {
                self.width = 0.0;
                let f = 1.0 / period;
                self.target = (f * ratio).min(max_frequency);
                let glide = self.ratio == ratio
                    && self.target <= (1.02 + 2.0 * f) * self.frequency
                    && self.target >= (0.98 - 2.0 * f) * self.frequency;
                self.ratio = ratio;
                self.smoothing = if glide {
                    (period * 0.00001).min(0.1)
                } else {
                    1.0
                };
            } else {
                let width = p.high as f32 / period;
                self.history[i].width = width;
                self.width = 0.0;
                if p.high as f32 >= sr * 0.001
                    && self
                        .history
                        .iter()
                        .all(|p| p.width >= width * 0.95 && p.width <= width * 1.05)
                {
                    self.width = self.history.iter().map(|p| p.width).sum::<f32>() / HISTORY as f32;
                }
                self.frequency = 1.0 / self.predict();
                self.countdown -= 1;
                if self.countdown == 0 {
                    self.next_ratio = ratio * 0.9999;
                    self.next_limit = denominator as f32;
                    if COMPLETE_RAMP && self.phase < self.limit {
                        self.catch_up = (0.01 + self.limit - self.phase) * (2000.0 / sr);
                    } else {
                        self.wrap();
                    }
                    self.countdown = denominator;
                } else {
                    let expected = self.limit - self.countdown as f32;
                    self.frequency *= (expected - self.phase + 1.0).max(0.01);
                }
            }
            self.timeout = (4.0 / self.target).max(sr * 3.0) as u32;
            self.current = (self.current + 1) % HISTORY as u32;
        }
        let current = &mut self.history[self.current as usize];
        current.duration = 0;
        current.high = 0;
        current.bucket = 0;
        self.next_bucket = sr * 0.0015;
        restarted
    }

    fn wrap(&mut self) {
        self.phase = 0.0;
        self.catch_up = 0.0;
        self.ratio = self.next_ratio;
        self.limit = self.next_limit;
    }

    pub(super) fn process<const COMPLETE_RAMP: bool>(
        &mut self,
        sr: f32,
        ratio: [u32; 2],
        high: bool,
        previous: bool,
        reset: &mut bool,
    ) -> f32 {
        let max_frequency = if COMPLETE_RAMP { 1000.0 } else { 8000.0 } / sr;
        if *reset {
            self.reset_pending = 1;
        }
        if high && !previous {
            *reset |= self.rising::<COMPLETE_RAMP>(sr, max_frequency, ratio[0], ratio[1]);
        }
        let p = &mut self.history[self.current as usize];
        p.duration = p.duration.saturating_add(1);
        p.high = p.high.saturating_add(u32::from(high));
        if p.duration as f32 >= self.next_bucket {
            p.bucket += 1;
            self.next_bucket *= 1.1892071;
        }
        if previous && !high && self.width > 0.0 && self.width < 1.0 && p.high != 0 {
            let next = self.limit - self.countdown as f32 + 1.0;
            self.frequency =
                (next - self.phase).max(0.0) * self.width / ((1.0 - self.width) * p.high as f32);
        }
        if self.fast_cycles == 3 {
            self.frequency += self.smoothing * (self.target - self.frequency);
            self.phase += self.frequency;
            // A divided clock can carry several cycles into the audio-rate path.
            // Release one cycle per sample to preserve the master ramp's wrap.
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            self.phase
        } else {
            if self.catch_up != 0.0 {
                self.phase += self.catch_up;
                if self.phase >= self.limit {
                    self.wrap();
                }
            } else {
                self.phase += self.frequency;
                if self.phase >= self.limit {
                    if self.frequency == max_frequency {
                        self.phase -= self.limit;
                    } else {
                        self.phase = self.limit;
                    }
                }
            }
            (self.phase * self.ratio).fract()
        }
    }
}
