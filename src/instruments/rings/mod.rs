//! Dispersive digital waveguide with string and pickup outputs.

use crate::dsp::{filter::Filter, modal_resonator::Resonator};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};
use std::f32::consts::{FRAC_1_SQRT_2, PI};

const FILTER_SHIFT: &[u8; 257 * 4] = include_bytes!("tables/filter-shift.f32le");

fn write(line: &mut [f32], head: &mut u32, sample: f32) {
    line[*head as usize] = sample;
    *head = head.wrapping_sub(1) & (line.len() as u32 - 1);
}

fn at(line: &[f32], head: u32, offset: i32) -> f32 {
    line[head.wrapping_add_signed(offset) as usize & (line.len() - 1)]
}

fn read(line: &[f32], head: u32, delay: f32) -> f32 {
    let offset = delay.floor() as i32;
    let a = at(line, head, offset);
    a + (delay - offset as f32) * (at(line, head, offset + 1) - a)
}

fn hermite(line: &[f32], head: u32, delay: f32) -> f32 {
    let n = delay.floor() as i32;
    let f = delay - n as f32;
    let (x0, x1) = (at(line, head, n), at(line, head, n + 1));
    let c = 0.5 * (x1 - at(line, head, n - 1));
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + 0.5 * (at(line, head, n + 2) - x0);
    ((a * f - (w + a)) * f + c) * f + x0
}

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed as f32 * (2. / 4294967296.) - 1.
}

fn dirty_cutoff(f: f32) -> f32 {
    let x = PI * f.min(0.499);
    x * (1. + 0.3736 * x * x)
}

fn dc_block(x: f32, state: &mut [f32; 2], pole: f32) -> f32 {
    let y = state[1] * pole + x - state[0];
    *state = [x, y];
    y
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Plucker {
    line: [f32; 256],
    head: u32,
    filter: Filter,
    remaining: u32,
    delay: f32,
    gain: f32,
}

impl Plucker {
    fn trigger(&mut self, frequency: f32, cutoff: f32, position: f32) {
        self.delay = (position * 0.9 + 0.05) / frequency;
        self.remaining = self.delay as u32;
        while self.delay >= 255. {
            self.delay *= 0.5;
        }
        self.gain = (1. - position) * 0.8;
        self.filter.configure(dirty_cutoff(cutoff * 8.), 1.);
    }

    fn tick(&mut self, seed: &mut u32) -> f32 {
        let burst = if self.remaining > 0 {
            self.remaining -= 1;
            noise(seed)
        } else {
            0.
        };
        let value = burst + self.gain * read(&self.line, self.head, self.delay);
        write(&mut self.line, &mut self.head, value);
        self.filter.tick(value).1
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StringVoice {
    string: [f32; 2048],
    string_head: u32,
    stretch: [f32; 1024],
    stretch_head: u32,
    plucker: Plucker,
    exciter: Filter,
    loss_filter: Filter,
    // Delay, pickup position, dispersion, filter delay compensation, FIR brightness and gain.
    previous: [f32; 6],
    fir: [f32; 2],
    input_dc: [f32; 2],
    bridge_dc: [f32; 2],
    curved_bridge: f32,
    dispersion_noise: f32,
    source_phase: f32,
    pickups: [f32; 2],
    previous_pickups: [f32; 2],
    seed: u32,
    gate: f32,
    peak: f32,
}

impl StringVoice {
    fn reset(&mut self, rate: f32) {
        *self = Self::zeroed();
        self.seed = 0x21;
        self.peak = 0.5;
        self.previous[0] = rate / 220.;
    }

    fn feedback(&mut self, delay: f32, dispersion: f32, noise_filter: f32, rate: f32) -> f32 {
        let random = noise(&mut self.seed) / (0.2 + noise_filter);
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
            let input = hermite(&self.string, self.string_head, main) + gain * read;
            write(&mut self.stretch, &mut self.stretch_head, input);
            read - gain * input
        } else {
            hermite(&self.string, self.string_head, delay)
        };
        let ac = dc_block(wave, &mut self.bridge_dc, 1. - 20. / rate);
        let wave = wave + bend * (ac - wave);
        let value = wave.abs() - 0.025;
        self.curved_bridge = (value.abs() + value) * if wave > 0. { 1. } else { -1.5 };
        wave
    }

    fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate as f32;
        let frequency = ctx.ins.control(2).clamp(8., 16000.) / rate;
        let structure = ctx.ins.control(3).clamp(0., 1.);
        let brightness = ctx.ins.control(4).clamp(0., 1.);
        let damping = ctx.ins.control(5).clamp(0., 1.);
        let position = ctx.ins.control(6).clamp(0., 1.);
        let delay = frequency.recip().clamp(4., 2044.);
        // Below the range of the delay line, run it more slowly and resample
        // the pickups. Carry the fractional clock and control ramps across blocks.
        let mut ratio = (delay * frequency).min(1.);
        if ratio >= 0.9999 {
            self.source_phase = 1.;
            ratio = 1.;
        }
        let rt60 = 0.07 * (8. * damping * (2. - damping)).exp2() * rate;
        let mut gain = ((-120. * delay / ratio / rt60).max(-127.) / 12.).exp2();
        let mut fir_brightness = brightness * brightness;
        let mut cutoff = (24. + damping * damping * 48. + fir_brightness * 24.).min(84.);
        let mut f = (frequency * (cutoff / 12.).exp2()).min(0.499);
        let infinite = (20. * (damping - 0.95)).clamp(0., 1.);
        gain += infinite * (1. - gain);
        fir_brightness += infinite * (1. - fir_brightness);
        f += infinite * (0.4999 - f);
        cutoff += infinite * (128. - cutoff);
        let x = PI * f;
        let z = x * x;
        let g = x
            * (1.
                + z * (0.3333314
                    + z * (0.1333924 + z * (0.05337406 + z * (0.002900525 + z * 0.009516809)))));
        self.loss_filter.configure(g, 0.5);
        let dispersion = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else {
            (structure - 0.26).max(0.) * 1.35135
        };
        let targets = [
            delay,
            0.5 - 0.98 * (position - 0.5).abs(),
            dispersion,
            1. - crate::dsp::table(FILTER_SHIFT, cutoff),
            fir_brightness,
            gain,
        ];
        let noise_filter = ((brightness - 1.) * 4.).exp2();
        let excitation_brightness = brightness * (2. - brightness);
        self.exciter.configure(
            dirty_cutoff(0.4 * ((excitation_brightness - 1.) * 9.).exp2()),
            0.8,
        );
        let strike_cutoff = (frequency * ((excitation_brightness - 0.5) * 8.).exp2()).min(0.499);
        let excitation = ctx.ins.audio(0);
        let input_dc = ctx.ins.control(0);
        let gates = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        let steps: [f32; 6] =
            std::array::from_fn(|i| (targets[i] - self.previous[i]) / out.len().max(1) as f32);
        for i in 0..out.len() {
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            if gate > 0. && self.gate <= 0. {
                self.plucker.trigger(frequency, strike_cutoff, position);
            }
            self.gate = gate;
            let input = excitation.get(i).copied().unwrap_or(input_dc);
            let ext = self
                .exciter
                .tick(if input.is_finite() {
                    input * FRAC_1_SQRT_2
                } else {
                    0.
                })
                .1;
            let excitation = dc_block(
                ext + self.plucker.tick(&mut self.seed),
                &mut self.input_dc,
                1. - 10. / rate,
            );
            self.source_phase += ratio;
            if self.source_phase > 1. {
                self.source_phase -= 1.;
                let [_, _, _, _, brightness, gain] = self.previous;
                for (v, step) in self.previous.iter_mut().zip(steps) {
                    *v += step;
                }
                let [delay, position, dispersion, compensation, _, _] = self.previous;
                let wave = excitation
                    + self.feedback(delay * compensation - 1., dispersion, noise_filter, rate);
                let h0 = (1. + brightness) * 0.5;
                let h1 = (1. - brightness) * 0.25;
                let filtered = gain * (h0 * self.fir[0] + h1 * (wave + self.fir[1]));
                self.fir = [wave, self.fir[0]];
                let s = self.loss_filter.tick(filtered).1;
                write(&mut self.string, &mut self.string_head, s);
                self.previous_pickups = self.pickups;
                self.pickups = [s, read(&self.string, self.string_head, delay * position)];
            }
            let pair = std::array::from_fn(|k| {
                self.previous_pickups[k]
                    + self.source_phase * (self.pickups[k] - self.previous_pickups[k])
            });
            [out[i], aux[i]] = crate::dsp::limit_pickups(pair, &mut self.peak);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ResonatorVoice {
    modal: Resonator,
    string: StringVoice,
    model: u32,
}

impl Unit for ResonatorVoice {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.model = u32::from(ctx.ins.control(7) >= 0.5);
        if self.model == 1 {
            self.string.reset(ctx.audio.sample_rate as f32);
        }
        self.modal.init(ctx)
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = u32::from(ctx.ins.control(7) >= 0.5);
        if model != self.model {
            if model == 1 {
                self.string.reset(ctx.audio.sample_rate as f32);
            } else {
                self.modal = Resonator::zeroed();
                let _ = self.modal.init(ctx);
            }
            self.model = model;
        }
        if model == 0 {
            self.modal.process(ctx)
        } else {
            self.string.render(ctx);
            DoneAction::Nothing
        }
    }
}
