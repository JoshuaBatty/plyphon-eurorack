//! Plaits drum exciters, resonators and synthetic drum voices.

mod analog_bass_drum;
mod analog_snare_drum;
mod bass_drum;
mod hi_hat;
mod overdrive;
pub(super) use hi_hat::HiHat;
mod snare_drum;
mod synthetic_bass_drum;
mod synthetic_snare_drum;
pub(super) use bass_drum::BassDrumEngine;
pub(super) use snare_drum::SnareDrumEngine;

use super::{
    block::{frequency, Parameters, SIZE},
    oscillator::Ramp,
    sine,
};
use crate::dsp::{filter::Filter, lookup_pitch_ratio as semitones_to_ratio};
use bytemuck::{Pod, Zeroable};

fn one_pole(out: &mut f32, input: f32, amount: f32) {
    *out += amount * (input - *out);
}
fn soft_clip(input: f32) -> f32 {
    let x = input.clamp(-3., 3.);
    x * (27. + x * x) / (27. + 9. * x * x)
}

#[derive(Clone, Copy)]
enum Mode {
    Low,
    Band,
    High,
}
#[derive(Clone, Copy)]
enum Approximation {
    Dirty,
    Fast,
}

fn tangent(f: f32, approximation: Approximation) -> f32 {
    let pi = std::f32::consts::PI;
    let pi3 = pi * pi * pi;
    match approximation {
        Approximation::Dirty => f * (pi + 0.3736 * pi3 * f * f),
        Approximation::Fast => {
            let f2 = f * f;
            f * (pi + f2 * (0.326 * pi3 + 0.1823 * pi3 * pi * pi * f2))
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OnePole {
    g: f32,
    gi: f32,
    state: f32,
}

impl OnePole {
    fn set_f(&mut self, f: f32, approximation: Approximation) {
        self.g = tangent(f, approximation);
        self.gi = 1. / (1. + self.g);
    }
    fn process(&mut self, x: f32, mode: Mode) -> f32 {
        let lp = (self.g * x + self.state) * self.gi;
        self.state = self.g * (x - lp) + lp;
        match mode {
            Mode::High => x - lp,
            _ => lp,
        }
    }
}

#[repr(transparent)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Svf(Filter);

impl Svf {
    fn set_f_q(&mut self, f: f32, q: f32, approximation: Approximation) {
        self.0.configure(tangent(f, approximation), q);
    }
    fn process(&mut self, x: f32, mode: Mode) -> f32 {
        let (hp, bp, lp) = self.0.multimode(x);
        match mode {
            Mode::Low => lp,
            Mode::Band => bp,
            Mode::High => hp,
        }
    }
}

#[repr(transparent)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SineOscillator(f32);

impl SineOscillator {
    fn next(&mut self, f: f32) -> f32 {
        self.0 += f.min(0.5);
        if self.0 >= 1. {
            self.0 -= 1.;
        }
        sine(self.0)
    }
}

fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed as f32 / 4294967296.
}
