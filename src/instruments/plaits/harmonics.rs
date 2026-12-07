//! A bank of 24 partials and a second bank with eight organ drawbars.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const ORGAN: [usize; 8] = [0, 1, 2, 3, 5, 7, 9, 11];

use super::sine;

fn spectrum(
    amplitudes: &mut [f32],
    indices: impl Clone + ExactSizeIterator<Item = usize>,
    centroid: f32,
    slope: f32,
    bumps: f32,
) {
    let margin = (1. / slope - 1.) / (1. + bumps);
    let center = centroid * (indices.len() as f32 - 1. + margin) - 0.5 * margin;
    let mut total = 0.001;
    for (i, index) in indices.clone().enumerate() {
        let order = (i as f32 - center).abs() * slope;
        let gain = 2. * (1. - order).max(0.);
        let gain = gain * gain * (1. + sine(0.25 + order * bumps));
        amplitudes[index] += 0.001 * (gain.powi(4) - amplitudes[index]);
        total += amplitudes[index];
    }
    for index in indices {
        amplitudes[index] *= total.recip();
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Harmonics {
    spectrum: [f32; 36],
    levels: [f32; 36],
    increments: [f32; 36],
    frequency: f32,
    frequency_step: f32,
    phase: f32,
    remaining: u32,
}

impl Harmonics {
    fn update(&mut self, f0: f32, timbre: f32, slope: f32, bumps: f32, frames: u32) {
        spectrum(&mut self.spectrum[..24], 0..24, timbre, slope, bumps);
        spectrum(
            &mut self.spectrum[24..],
            ORGAN.into_iter(),
            timbre,
            slope,
            bumps,
        );
        self.increments = std::array::from_fn(|i| {
            let order = if i >= 24 { i - 23 } else { i + 1 };
            let target = self.spectrum[i] * (1. - 2. * f0 * order as f32).max(0.);
            (target - self.levels[i]) / frames as f32
        });
        self.frequency_step = (f0 - self.frequency) / frames as f32;
        self.remaining = frames;
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate as f32;
        let hz = ctx.ins.control(0).clamp(8., 16000.);
        let harmonics = ctx.ins.control(1).clamp(0., 1.);
        let timbre = ctx.ins.control(2).clamp(0., 1.);
        let morph = ctx.ins.control(3).clamp(0., 1.);
        if let Some((out, aux)) = ctx.outs.audio_pair(0, 1) {
            self.fill(rate, [hz, harmonics, timbre, morph], out, aux);
        }
    }

    pub(super) fn fill(
        &mut self,
        rate: f32,
        [hz, harmonics, timbre, morph]: [f32; 4],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let f0 = (hz / rate).min(0.5);
        let slope = 0.01 + 1.99 * ((1. - 0.6 * harmonics) * morph).powi(3);
        let bumps = 16. * harmonics * harmonics;
        // The firmware updates the spectrum every twelve hardware samples.
        let interval = super::control_interval(rate);
        for (main, organ) in out.iter_mut().zip(aux) {
            if self.remaining == 0 {
                self.update(f0, timbre, slope, bumps, interval);
            }
            self.remaining -= 1;
            self.frequency += self.frequency_step;
            self.phase = (self.phase + self.frequency).fract();
            let fundamental = sine(self.phase);
            let coefficient = 2. * fundamental;
            *main = 0.;
            *organ = 0.;
            // The high bank has its own quadrature seed in the firmware.
            for group in 0..3 {
                let (mut previous, mut current) = if group == 1 {
                    (sine(12. * self.phase + 0.25), sine(13. * self.phase))
                } else {
                    (1., fundamental)
                };
                let mut sum = 0.;
                for (level, increment) in self.levels[group * 12..][..12]
                    .iter_mut()
                    .zip(&self.increments[group * 12..][..12])
                {
                    *level += increment;
                    sum += *level * current;
                    (previous, current) = (current, coefficient * current - previous);
                }
                if group == 2 {
                    *organ = sum;
                } else {
                    *main += sum;
                }
            }
        }
    }
}
