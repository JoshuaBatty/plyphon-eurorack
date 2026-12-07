//! Two clocked noise sources and the Plaits resonant multimode outputs.

use super::block::{frequency, Parameters, SIZE as BLOCK};
use crate::dsp::{
    bipolar_noise,
    filter::{accurate_tangent, Filter},
    lookup_pitch_ratio,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ClockedNoise {
    phase: f32,
    held: f32,
    next: f32,
    frequency: f32,
}

impl ClockedNoise {
    fn render(&mut self, sync: bool, target: f32, seed: &mut u32) -> [f32; BLOCK] {
        let step = (target.clamp(0., 1.) - self.frequency) / BLOCK as f32;
        if sync {
            self.phase = 1.;
        }
        std::array::from_fn(|_| {
            self.frequency += step;
            let raw = bipolar_noise(seed);
            let mut value = self.next;
            self.next = 0.;
            self.phase += self.frequency;
            if self.phase >= 1. {
                self.phase -= 1.;
                let t = self.phase / self.frequency;
                let change = raw - self.held;
                value += change * (0.5 * t * t);
                self.next = change * (-0.5 * (1. - t) * (1. - t));
                self.held = raw;
            }
            self.next += self.held;
            let mix = (4. * (self.frequency - 0.25)).clamp(0., 1.);
            value + mix * (raw - value)
        })
    }
}

pub(super) struct Settings {
    filter: [f32; 4],
    clocks: [f32; 2],
}

impl Settings {
    pub(super) fn new(p: &Parameters) -> Self {
        let lowest = if p.patched { -24. } else { 0. };
        let Parameters {
            note,
            harmonics,
            timbre,
            morph,
            ..
        } = *p;
        let f0 = frequency(note);
        let f1 = frequency(note + harmonics * 48. - 24.);
        let clock = frequency(timbre * (128. - lowest) + lowest);
        Self {
            filter: [f0, f1, 0.5 * lookup_pitch_ratio(morph * 120.), harmonics],
            clocks: [clock, clock * f1 / f0],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Noise {
    clocks: [ClockedNoise; 2],
    filters: [Filter; 2],
    previous: [f32; 4],
    peak: [f32; 2],
}

impl Noise {
    pub(super) fn new() -> Self {
        Self {
            clocks: [ClockedNoise {
                frequency: 0.001,
                ..ClockedNoise::zeroed()
            }; 2],
            peak: [0.5; 2],
            ..Self::zeroed()
        }
    }

    pub(super) fn fill(
        &mut self,
        settings: &Settings,
        sync: bool,
        seed: &mut u32,
        lanes: &mut [[f32; BLOCK]; 2],
    ) {
        // Each source draws twelve consecutive random words before the next source runs.
        let a = self.clocks[0].render(sync, settings.clocks[0], seed);
        let b = self.clocks[1].render(sync, settings.clocks[1], seed);
        let steps: [f32; 4] =
            std::array::from_fn(|i| (settings.filter[i] - self.previous[i]) / BLOCK as f32);
        for (i, (a, b)) in a.into_iter().zip(b).enumerate() {
            let mut frame = [0.; 2];
            for (v, step) in self.previous.iter_mut().zip(steps) {
                *v += step;
            }
            let [f0, f1, q, mode] = self.previous;
            let gain = 1. / ((0.5 + q) * 40. * f0).sqrt();
            self.filters[0].configure(accurate_tangent(f0), q);
            self.filters[1].configure(accurate_tangent(f1), q);
            // The first bandpass uses the same input and integrator states as the main output.
            let (hp, bp, lp) = self.filters[0].multimode(a * gain);
            let balance = 1. - 2. * mode;
            frame[0] =
                balance.min(0.) * hp + (1. - 2. * (mode - 0.5).abs()) * bp + balance.max(0.) * lp;
            frame[1] = bp + self.filters[1].tick(b * gain).0;
            for (sample, peak) in frame.iter_mut().zip(&mut self.peak) {
                let level = sample.abs();
                *peak += (level - *peak) * if level > *peak { 0.05 } else { 0.00002 };
                *sample = *sample * peak.max(1.).recip() * 0.8;
            }
            lanes[0][i] = frame[0];
            lanes[1][i] = frame[1];
        }
    }
}
