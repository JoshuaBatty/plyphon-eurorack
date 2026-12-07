//! Pulse-train prediction and audio-rate phase locking used by Stages and Tides 2018.
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Pulse {
    high: u32,
    duration: u32,
    width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct RampExtractor {
    pulses: [Pulse; 16],
    error: [f32; 9],
    prediction: [f32; 9],
    index: u32,
    width: f32,
    phase: f32,
    frequency: f32,
    smoothed: f32,
    target: f32,
    glide: f32,
    ratio: f32,
    limit: f32,
    countdown: u32,
    timeout: u32,
    period: u32,
    high: u32,
}

impl RampExtractor {
    pub(crate) fn reset(&mut self, rate: f32) {
        let period = rate * 0.5;
        let frequency = 0.1 / rate;
        *self = Self {
            pulses: [Pulse {
                high: (rate * 0.25) as u32,
                duration: period as u32,
                width: 0.5,
            }; 16],
            prediction: [period; 9],
            error: [50.; 9],
            frequency,
            smoothed: frequency,
            target: frequency,
            glide: 0.1,
            ratio: 1.,
            countdown: 1,
            timeout: rate as u32 * 3,
            period: frequency.recip() as u32,
            ..Self::zeroed()
        };
        self.pulses[0].high = 0;
        self.pulses[0].duration = 0;
        self.error[0] = 0.;
    }

    fn predict(&mut self, index: usize, period: f32) -> f32 {
        let mut best = 0;
        for i in 0..9 {
            let delta = self.prediction[i] - period;
            let error = delta * delta;
            self.error[i] +=
                (error - self.error[i]) * if error > self.error[i] { 0.7 } else { 0.2 };
            self.prediction[i] = if i == 0 {
                self.prediction[i] + 0.5 * (period - self.prediction[i])
            } else {
                self.pulses[(index + 17 - i) % 16].duration as f32
            };
            if self.error[i] < self.error[best] {
                best = i;
            }
        }
        self.prediction[best].max(1.)
    }

    fn rising(&mut self, rate: f32, min_period: f32, audio: bool, ratio: f32, q: u32, size: usize) {
        let index = self.index as usize;
        let pulse = self.pulses[index];
        if pulse.duration >= self.timeout {
            self.countdown = q;
            self.phase = 0.;
            self.ratio = ratio;
            self.limit = q as f32;
            self.timeout = pulse.duration.saturating_mul(4);
        } else {
            let period = pulse.duration.max(1) as f32;
            self.countdown -= 1;
            if audio {
                let f = period.recip();
                let mut error = 0.;
                if self.countdown == 0 {
                    self.countdown = q;
                    let expected = (2. * size as f32 / period * ratio).fract();
                    error = self.phase - expected;
                    if error > 0.5 {
                        error -= 1.;
                    } else if error < -0.5 {
                        error += 1.;
                    }
                }
                let adjust = (1. - self.glide * error / ratio).clamp(0.99, 1.01);
                self.target = (ratio * f * adjust).min(0.125);
                let jump = self.ratio != ratio
                    || self.target > (1.02 + 2. * f) * self.smoothed
                    || self.target < (0.98 - 2. * f) * self.smoothed;
                self.ratio = ratio;
                self.glide = if jump {
                    1.
                } else {
                    (period * 0.00001).min(0.1)
                };
            } else {
                self.target = if period < min_period {
                    period.recip()
                } else {
                    let width = pulse.high as f32 / period;
                    self.pulses[index].width = width;
                    self.width = if pulse.high >= 32
                        && self.pulses.iter().all(|p| {
                            p.width >= width * (1. - 0.05) && p.width <= width * (1. + 0.05)
                        }) {
                        self.pulses.iter().map(|p| p.width).sum::<f32>() / 16.
                    } else {
                        0.
                    };
                    self.predict(index, period).recip()
                };
                self.frequency = self.target;
                if self.countdown == 0 {
                    self.phase = 0.;
                    self.countdown = q;
                    self.ratio = ratio;
                    self.limit = q as f32;
                } else {
                    self.frequency *=
                        (self.limit - self.countdown as f32 - self.phase + 1.).max(0.01);
                }
            }
            self.timeout = (4. / self.target).max(rate * 3.) as u32;
            self.index = (self.index + 1) % 16;
        }
        self.pulses[self.index as usize].duration = 0;
        self.pulses[self.index as usize].high = 0;
    }

    /// Fills one control interval with phase and returns its final frequency in cycles per sample.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn process(
        &mut self,
        rate: f32,
        threshold_hz: f32,
        audio: bool,
        integer: bool,
        (ratio, q): (f32, u32),
        gates: &[u32],
        ramp: &mut [f32],
    ) -> f32 {
        for (&high, sample) in gates.iter().zip(ramp) {
            let previous = self.high;
            self.high = high;
            if high != 0 && previous == 0 {
                self.rising(
                    rate,
                    (threshold_hz / rate).recip(),
                    audio,
                    ratio,
                    q,
                    gates.len(),
                );
            }
            let p = &mut self.pulses[self.index as usize];
            p.duration = p.duration.saturating_add(1);
            p.high = p.high.saturating_add(high);
            if audio {
                self.smoothed += self.glide * (self.target - self.smoothed);
                if integer {
                    let period = self.smoothed.recip() as u32;
                    if period.abs_diff(self.period) > 1 {
                        self.period = period;
                        self.frequency = (period as f32).recip();
                    }
                } else {
                    self.frequency = self.smoothed;
                }
                self.phase += self.frequency;
                if self.phase >= 1. {
                    self.phase -= 1.;
                }
                *sample = self.phase;
            } else {
                if previous != 0 && high == 0 && self.width > 0. && self.width < 1. && p.high > 0 {
                    let next = self.limit - self.countdown as f32 + 1.;
                    self.frequency = (next - self.phase).max(0.) * self.width
                        / ((1. - self.width) * p.high as f32);
                }
                self.phase = (self.phase + self.frequency).min(self.limit);
                *sample = (self.phase * self.ratio).fract();
            }
        }
        if audio {
            self.frequency
        } else {
            self.frequency * self.ratio
        }
    }
}
