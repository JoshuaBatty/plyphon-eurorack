//! The string delay, loop losses and two pickups shared by the string models.

use super::filter::Filter;
use crate::dsp::filter::accurate_tangent;
use bytemuck::{Pod, Zeroable};

pub(crate) const LINE_LENGTH: usize = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct StringLoop {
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

pub(crate) struct StringSettings {
    pub frequency: f32,
    pub brightness: f32,
    pub damping: f32,
    pub position: f32,
    pub dispersion: f32,
}

impl StringLoop {
    pub(crate) fn start(&mut self, rate: f32) {
        self.previous[0] = rate / 220.;
    }

    pub(crate) fn configure(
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

    pub(crate) fn source_ticks(&self, frames: usize) -> usize {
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

    pub(crate) fn tick(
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

const FILTER_SHIFT: &[u8; 257 * 4] = include_bytes!("tables/filter-shift.f32le");

pub(crate) fn write(line: &mut [f32], head: &mut u32, sample: f32) {
    line[*head as usize] = sample;
    *head = head.wrapping_sub(1) & (line.len() as u32 - 1);
}

fn at(line: &[f32], head: u32, offset: i32) -> f32 {
    line[head.wrapping_add_signed(offset) as usize & (line.len() - 1)]
}

pub(crate) fn read(line: &[f32], head: u32, delay: f32) -> f32 {
    let offset = delay.floor() as i32;
    let a = at(line, head, offset);
    a + (delay - offset as f32) * (at(line, head, offset + 1) - a)
}

pub(crate) fn hermite(line: &[f32], head: u32, delay: f32) -> f32 {
    let n = delay.floor() as i32;
    let f = delay - n as f32;
    crate::dsp::hermite([-1, 0, 1, 2].map(|i| at(line, head, n + i)), f)
}

pub(crate) fn dc_block(x: f32, state: &mut [f32; 2], pole: f32) -> f32 {
    let y = state[1] * pole + x - state[0];
    *state = [x, y];
    y
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Dispersion {
    stretch: [f32; 1024],
    stretch_head: u32,
    bridge_dc: [f32; 2],
    curved_bridge: f32,
    dispersion_noise: f32,
    pub(crate) noise_filter: f32,
    pub(crate) bridge_pole: f32,
}

impl Dispersion {
    pub(crate) fn feedback(
        &mut self,
        string: &[f32],
        head: u32,
        delay: f32,
        dispersion: f32,
        random: f32,
    ) -> f32 {
        let noise_filter = self.noise_filter;
        let random = random / (0.2 + noise_filter);
        self.dispersion_noise += noise_filter * (random - self.dispersion_noise);
        let noise_amount = (4. * (dispersion - 0.75).max(0.)).powi(2) * 0.025;
        let bend = (-dispersion).max(0.);
        let delay = delay
            * (1. + self.dispersion_noise * noise_amount - self.curved_bridge * bend * bend * 0.01);
        let stretch = delay * dispersion.max(0.) * (2. - dispersion) * 0.475;
        let main = delay - stretch;
        let wave = if stretch >= 4. && main >= 4. {
            let gain = -0.618 * dispersion / (0.15 + dispersion.abs());
            let read = at(&self.stretch, self.stretch_head, stretch as i32);
            let input = hermite(string, head, main) + gain * read;
            write(&mut self.stretch, &mut self.stretch_head, input);
            read - gain * input
        } else {
            hermite(string, head, delay)
        };
        let ac = dc_block(wave, &mut self.bridge_dc, self.bridge_pole);
        let wave = wave + bend * (ac - wave);
        let value = wave.abs() - 0.025;
        self.curved_bridge = (value.abs() + value) * if wave > 0. { 1. } else { -1.5 };
        wave
    }
}
