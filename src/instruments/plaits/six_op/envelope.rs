//! Multi-segment envelope generator.
//!
//! The classic constant-time design (as found in many of the original author's other designs) might
//! cause differences in behavior from the original DX-series envelopes, in
//! particular when jumping to the last segment before having reached the sustain
//! phase.
//!
//! The unusual RenderAtSample() method allows the evaluation of the envelope at
//! an arbitrary point in time, used in the six-operator engine's "envelope scrubbing" feature.
//!
//! A couple of quirks from the DX-series' operator envelopes are implemented,
//! namely:
//! - vaguely logarithmic shape for ascending segments.
//! - direct jump above a threshold for ascending segments.
//! - specific logic and rates for plateaus.

// Based on MIT-licensed code (c) 2021 by Emilie Gillet (emilie.o.gillet@gmail.com)

use super::dx_units::{
    operator_envelope_increment, operator_level, pitch_envelope_increment, pitch_envelope_level,
};
use bytemuck::{Pod, Zeroable};

pub const PREVIOUS_LEVEL: f32 = -100.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Envelope {
    pub stage: u32,
    pub phase: f32,
    pub start: f32,

    increment: [f32; 4],
    level: [f32; 4],
    scale: f32,
}

impl Envelope {
    #[inline]
    pub fn init(&mut self, scale: f32) {
        self.scale = scale;
        self.stage = 3;
        self.phase = 1.0;
        self.start = 0.0;

        for i in 0..4 {
            self.increment[i] = 0.001;
            self.level[i] = 1.0 / (1 << i) as f32;
        }

        self.level[3] = 0.0;
    }

    #[inline]
    pub fn render_at_sample<const AMP: bool>(&self, mut t: f32, gate_duration: f32) -> f32 {
        if t > gate_duration {
            // Check how far we are into the release phase.
            let phase = (t - gate_duration) * self.increment[3];
            return if phase >= 1.0 {
                self.level[3]
            } else {
                self.value::<AMP>(
                    3,
                    phase,
                    self.render_at_sample::<AMP>(gate_duration, gate_duration),
                )
            };
        }

        let mut stage = 0;

        while stage < 3 {
            let stage_duration = 1.0 / self.increment[stage];
            if t < stage_duration {
                break;
            }
            t -= stage_duration;

            stage += 1;
        }

        if stage == 3 {
            t -= gate_duration;
            if t <= 0.0 {
                return self.level[2];
            } else if t * self.increment[3] > 1.0 {
                return self.level[3];
            }
        }

        self.value::<AMP>(stage, t * self.increment[stage], PREVIOUS_LEVEL)
    }

    #[inline]
    pub fn render<const AMP: bool>(
        &mut self,
        gate: bool,
        rate: f32,
        ad_scale: f32,
        release_scale: f32,
    ) -> f32 {
        if gate {
            if self.stage == 3 {
                self.start = self.current_value::<AMP>();
                self.stage = 0;
                self.phase = 0.0;
            }
        } else if self.stage != 3 {
            self.start = self.current_value::<AMP>();
            self.stage = 3;
            self.phase = 0.0;
        }

        self.phase += self.increment[self.stage as usize]
            * rate
            * (if self.stage == 3 {
                release_scale
            } else {
                ad_scale
            });
        if self.phase >= 1.0 {
            if self.stage >= 2 {
                self.phase = 1.0;
            } else {
                self.phase = 0.0;
                self.stage += 1;
            }
            self.start = PREVIOUS_LEVEL;
        }

        self.current_value::<AMP>()
    }

    #[inline]
    fn current_value<const AMP: bool>(&self) -> f32 {
        self.value::<AMP>(self.stage as usize, self.phase, self.start)
    }

    #[inline]
    fn value<const AMP: bool>(&self, stage: usize, mut phase: f32, start_level: f32) -> f32 {
        let mut from = if start_level == PREVIOUS_LEVEL {
            self.level[(stage + 3) % 4]
        } else {
            start_level
        };

        let mut to = self.level[stage];

        if AMP && from < to {
            from = f32::max(6.7, from);
            to = f32::max(6.7, to);
            phase *= (2.5 - phase) * 0.666667;
        }

        phase * (to - from) + from
    }

    pub fn set_operator(&mut self, rate: &[u8; 4], level: &[u8; 4], global_level: u8) {
        // Configure levels.
        for (i, level) in level.iter().enumerate().take(4) {
            let mut level_scaled = operator_level(*level) as i32;
            level_scaled = (level_scaled & !1) + global_level as i32 - 133;
            self.level[i] = 0.125
                * (if level_scaled < 1 {
                    0.5
                } else {
                    level_scaled as f32
                });
        }

        // Configure increments.
        for i in 0..4 {
            let mut increment = operator_envelope_increment(rate[i]);
            let mut from = self.level[(i + 3) % 4];
            let mut to = self.level[i];

            if from == to {
                // Quirk: for plateaux, the increment is scaled.
                increment *= 0.6;
                if i == 0 && level[i] == 0 {
                    // Quirk: the attack plateau is faster.
                    increment *= 20.0;
                }
            } else if from < to {
                from = f32::max(6.7, from);
                to = f32::max(6.7, to);
                if from == to {
                    // Quirk: because of the jump, the attack might disappear.
                    increment = 1.0;
                } else {
                    // Quirk: because of the weird shape, the rate is adjusted.
                    increment *= 7.2 / (to - from);
                }
            } else {
                increment *= 1.0 / (from - to);
            }

            self.increment[i] = increment * self.scale;
        }
    }

    pub fn set_pitch(&mut self, rate: &[u8; 4], level: &[u8; 4]) {
        // Configure levels.
        for (i, level) in level.iter().enumerate().take(4) {
            self.level[i] = pitch_envelope_level(*level);
        }

        // Configure increments.
        for (i, rate) in rate.iter().enumerate().take(4) {
            let from = self.level[(i + 3) % 4];
            let to = self.level[i];
            let mut increment = pitch_envelope_increment(*rate);

            if from != to {
                increment *= 1.0 / f32::abs(from - to);
            } else if i != 3 {
                increment = 0.2;
            }

            self.increment[i] = increment * self.scale;
        }
    }
}
