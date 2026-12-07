//! Per-grain attack, sustain and release in samples.

use bytemuck::{Pod, Zeroable};

mod allocator;
mod reverb;
mod seed_clock;
pub(crate) mod synth;
mod wavetable;
pub(crate) use wavetable::{WaveSettings, WavetableGrain};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Envelope {
    attack: f32,
    sustain: f32,
    release: f32,
    smoothness: f32,
}

impl Envelope {
    pub(crate) fn new(length: f32, shape: f32, rate: f32) -> Self {
        let sustain = (1. - 3. * shape).max(0.);
        let mut attack = ((shape - 1. / 3.) * 1.5).max(0.);
        if attack < 0.5 {
            attack = 4. * attack.powi(3);
        }
        Self {
            smoothness: 2. * attack.min(1. - attack),
            attack: (length * attack).max(0.0005 * rate * (1. + 3. * sustain)),
            sustain: (length * sustain).max(2.),
            release: (length * (1. - attack) * (1. - sustain)).max(0.010 * rate),
        }
    }

    pub(crate) fn duration(&self) -> u32 {
        (self.attack + self.sustain + self.release).ceil() as u32
    }

    // A zeroed envelope marks a grain that uses the Clouds window.
    pub(crate) fn gain(&self, age: f32) -> Option<f32> {
        if self.attack == 0. {
            return None;
        }
        let (t, base) = if age < self.attack {
            let t = age / self.attack;
            (t, t)
        } else if age < self.attack + self.sustain {
            return Some(1.);
        } else {
            let t = (1. - (age - self.attack - self.sustain) / self.release).clamp(0., 1.);
            (t, t.powi(4))
        };
        Some(self.curve(t, base))
    }

    fn curve(&self, t: f32, base: f32) -> f32 {
        base + (t * t * (3. - 2. * t) - base) * self.smoothness
    }
}
