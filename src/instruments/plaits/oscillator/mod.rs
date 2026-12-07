//! Band-limited oscillator primitives and interpolation between block controls.

mod divide_down;
mod fast_sine;
mod grainlet;
mod nes_triangle;
pub(super) use fast_sine::FastSineOscillator;
pub(super) use nes_triangle::NesTriangleOscillator;
mod variable_saw;
pub(super) use divide_down::StringSynthOscillator;
mod variable_shape;
mod z;

pub(super) use grainlet::GrainletOscillator;
pub(super) use variable_saw::VariableSawOscillator;
pub(super) use variable_shape::VariableShapeOscillator;
pub(super) use z::ZOscillator;

pub(super) struct Ramp<'a> {
    state: &'a mut f32,
    step: f32,
}

impl<'a> Ramp<'a> {
    pub(super) fn new(state: &'a mut f32, target: f32, size: usize) -> Self {
        let step = (target - *state) / size as f32;
        Self { state, step }
    }
    pub(super) fn next(&mut self) -> f32 {
        *self.state += self.step;
        *self.state
    }
    fn subsample(&self, fraction: f32) -> f32 {
        *self.state + fraction * self.step
    }
}

pub(super) fn this_blep_sample(t: f32) -> f32 {
    0.5 * t * t
}
pub(super) fn next_blep_sample(t: f32) -> f32 {
    -this_blep_sample(1. - t)
}
fn this_integrated_blep_sample(t: f32) -> f32 {
    super::waveshaping::integrated_blep(1. - t)
}
use super::waveshaping::integrated_blep as next_integrated_blep_sample;
