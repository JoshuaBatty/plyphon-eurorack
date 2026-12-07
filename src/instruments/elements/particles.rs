//! Gated random impacts from the Elements particle strike exciter.

use bytemuck::{Pod, Zeroable};

const WORD_RANGE: f32 = 4294967296.;

/// Per-synth random state and time left until the next gated impact.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Particles {
    remaining: f64,
    state: f32,
    range: f32,
    seed: u32,
    seeded: u32,
}

impl Particles {
    fn word(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed
    }

    fn random(&mut self) -> f32 {
        self.word() as f32 / WORD_RANGE
    }

    pub(super) fn tick(
        &mut self,
        high: bool,
        rising: bool,
        shape: f32,
        pulse: f32,
        rate: f64,
    ) -> f32 {
        if !high {
            return 0.;
        }
        if rising {
            if self.seeded == 0 {
                self.seed = 0x21;
                self.seeded = 1;
            }
            let start = self.random();
            self.state = 1. - 0.6 * start * start;
            self.remaining = 0.;
            self.range = 1.;
        }

        let mut impulse = 0.;
        if self.remaining <= 0. {
            let r = self.random();
            let amount = 1.05 + 0.5 * r * r;
            if self.word() > (0.7 * WORD_RANGE) as u32 {
                self.state = (self.state * amount).min(self.range + 0.25);
            } else if self.word() < (0.3 * WORD_RANGE) as u32 {
                self.state = (self.state / amount).max(0.02);
            }
            let delay = (self.state * 0.15 * 32000.) as u32;
            // A native interval spans delay + 1 frames. Accumulate in integer
            // clock units so rounding each host onset cannot shift later ones.
            self.remaining += f64::from(delay + 1) * rate;
            let loss = 1. - self.range;
            impulse = self.state * pulse * (1. - loss * loss);
            let decay = 1. - shape;
            self.range *= 1. - decay * decay * 0.5;
        }
        self.remaining -= 32000.;
        impulse
    }
}
