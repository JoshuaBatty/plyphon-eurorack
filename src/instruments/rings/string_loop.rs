//! The string delay, loop losses and two pickups shared by the string models.

use super::{read, write, Filter, FILTER_SHIFT};
use crate::dsp::filter::accurate_tangent;
use bytemuck::{Pod, Zeroable};

pub(super) const LINE_LENGTH: usize = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct StringLoop {
    head: u32,
    loss_filter: Filter,
    // Delay, pickup position, dispersion, filter compensation, FIR brightness and gain.
    previous: [f32; 6],
    step: [f32; 6],
    fir: [f32; 2],
    source_phase: f32,
    ratio: f32,
    pickups: [f32; 2],
    previous_pickups: [f32; 2],
}

pub(super) struct StringSettings {
    pub frequency: f32,
    pub brightness: f32,
    pub damping: f32,
    pub position: f32,
    pub dispersion: f32,
}

impl StringLoop {
    pub(super) fn start(&mut self, rate: f32) {
        self.previous[0] = rate / 220.;
    }

    pub(super) fn configure(
        &mut self,
        rate: f32,
        settings: StringSettings,
        frames: usize,
        gain_from_octaves: impl Fn(f32) -> f32,
    ) {
        let StringSettings {
            frequency,
            brightness,
            damping,
            position,
            dispersion,
        } = settings;
        let delay = frequency.recip().clamp(4., 2044.);
        // The lowest notes run the delay line on a slower clock.
        self.ratio = (delay * frequency).min(1.);
        if self.ratio >= 0.9999 {
            self.source_phase = 1.;
            self.ratio = 1.;
        }
        let rt60 = 0.07 * gain_from_octaves(8. * damping * (2. - damping)) * rate;
        let mut gain = gain_from_octaves((-120. * delay / self.ratio / rt60).max(-127.) / 12.);
        let mut fir_brightness = brightness * brightness;
        let mut cutoff = (24. + damping * damping * 48. + fir_brightness * 24.).min(84.);
        let mut f = (frequency * gain_from_octaves(cutoff / 12.)).min(0.499);
        let infinite = (20. * (damping - 0.95)).clamp(0., 1.);
        gain += infinite * (1. - gain);
        fir_brightness += infinite * (1. - fir_brightness);
        f += infinite * (0.4999 - f);
        cutoff += infinite * (128. - cutoff);
        self.loss_filter.configure(accurate_tangent(f), 0.5);
        let targets = [
            delay,
            0.5 - 0.98 * (position - 0.5).abs(),
            dispersion,
            1. - crate::dsp::table(FILTER_SHIFT, cutoff),
            fir_brightness,
            gain,
        ];
        self.step = std::array::from_fn(|i| (targets[i] - self.previous[i]) / frames.max(1) as f32);
    }

    pub(super) fn source_ticks(&self, frames: usize) -> usize {
        if self.ratio == 1. {
            return frames;
        }
        let mut phase = self.source_phase;
        let mut count = 0;
        for _ in 0..frames {
            phase += self.ratio;
            if phase > 1. {
                phase -= 1.;
                count += 1;
            }
        }
        count
    }

    pub(super) fn tick(
        &mut self,
        line: &mut [f32],
        excitation: f32,
        feedback: impl FnOnce(&[f32], u32, f32, f32) -> f32,
    ) -> [f32; 2] {
        self.source_phase += self.ratio;
        if self.source_phase > 1. {
            self.source_phase -= 1.;
            let [_, _, _, _, brightness, gain] = self.previous;
            for (v, step) in self.previous.iter_mut().zip(self.step) {
                *v += step;
            }
            let [delay, position, dispersion, compensation, _, _] = self.previous;
            let wave =
                excitation + feedback(line, self.head, delay * compensation - 1., dispersion);
            let h0 = (1. + brightness) * 0.5;
            let h1 = (1. - brightness) * 0.25;
            let filtered = gain * (h0 * self.fir[0] + h1 * (wave + self.fir[1]));
            self.fir = [wave, self.fir[0]];
            let sample = self.loss_filter.tick(filtered).1;
            write(line, &mut self.head, sample);
            self.previous_pickups = self.pickups;
            self.pickups = [sample, read(line, self.head, delay * position)];
        }
        std::array::from_fn(|k| {
            self.previous_pickups[k]
                + self.source_phase * (self.pickups[k] - self.previous_pickups[k])
        })
    }
}
