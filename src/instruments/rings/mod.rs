//! Rings modal, dispersive string and sympathetic string voices.

mod fm;
mod poly;
use crate::dsp::reverb;
mod string_loop;
mod string_reverb;
mod sympathetic;

use crate::dsp::{bipolar_noise as noise, filter::Filter, modal_resonator::Resonator};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec, unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;
use std::f32::consts::{FRAC_1_SQRT_2, PI};
use string_loop::{StringLoop, StringSettings, LINE_LENGTH};
use sympathetic::Sympathetic;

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
    crate::dsp::hermite([-1, 0, 1, 2].map(|i| at(line, head, n + i)), f)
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
    string: [f32; LINE_LENGTH],
    loop_state: StringLoop,
    dispersion: Dispersion,
    plucker: Plucker,
    exciter: Filter,
    input_dc: [f32; 2],
    seed: u32,
    gate: f32,
    peak: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Dispersion {
    stretch: [f32; 1024],
    stretch_head: u32,
    bridge_dc: [f32; 2],
    curved_bridge: f32,
    dispersion_noise: f32,
    noise_filter: f32,
    bridge_pole: f32,
}

impl Dispersion {
    fn feedback(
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

impl StringVoice {
    fn pickups(&mut self, excitation: f32) -> [f32; 2] {
        self.loop_state.tick(
            &mut self.string,
            excitation,
            |line, head, delay, dispersion| {
                self.dispersion
                    .feedback(line, head, delay, dispersion, noise(&mut self.seed))
            },
        )
    }

    fn reset(&mut self, rate: f32) {
        *self = Self::zeroed();
        self.seed = 0x21;
        self.peak = 0.5;
        self.loop_state.start(rate);
    }

    fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate as f32;
        let frequency = ctx.ins.control(2).clamp(8., 16000.) / rate;
        let structure = ctx.ins.control(3).clamp(0., 1.);
        let brightness = ctx.ins.control(4).clamp(0., 1.);
        let damping = ctx.ins.control(5).clamp(0., 1.);
        let position = ctx.ins.control(6).clamp(0., 1.);
        let dispersion = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else {
            (structure - 0.26).max(0.) * 1.35135
        };
        self.dispersion.noise_filter = ((brightness - 1.) * 4.).exp2();
        self.dispersion.bridge_pole = 1. - 20. / rate;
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
        self.loop_state.configure(
            rate,
            StringSettings {
                frequency,
                brightness,
                damping,
                position,
                dispersion,
            },
            out.len(),
            f32::exp2,
        );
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
            let pair = self.pickups(excitation);
            [out[i], aux[i]] = crate::dsp::limit_pickups(pair, &mut self.peak, 1.4);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ResonatorVoice {
    reverb: string_reverb::StringReverb,
    modal: Resonator,
    string: StringVoice,
    sympathetic: Sympathetic,
    fm: fm::Fm,
    model: u32,
    chord: u32,
    voices: u32,
}

/// Reserves the eight sympathetic delay lines for the extended input layout.
pub(crate) struct Constructor;

impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        match ctx.input_rates.len() {
            8 => Ok(unit_spec(ResonatorVoice::zeroed())),
            9 => Ok(unit_spec_aux(
                ResonatorVoice::zeroed(),
                sympathetic::STRINGS * size_of::<[f32; LINE_LENGTH]>(),
                align_of::<f32>(),
            )),
            12 => Ok(unit_spec_aux(
                ResonatorVoice::zeroed(),
                poly::BYTES,
                align_of::<poly::Part>(),
            )),
            _ => Err(BuildError::WrongInputCount),
        }
    }
}

fn selected_model(ctx: &ProcessCtx<'_>) -> u32 {
    let last = if ctx.ins.len() == 8 { 1. } else { 5. };
    ctx.ins.control(7).round().clamp(0., last) as u32
}

fn selected_voices(ctx: &ProcessCtx<'_>) -> u32 {
    if ctx.ins.len() != 12 {
        return 0;
    }
    let count = (ctx.ins.control(9).round() as u32).clamp(1, 4);
    if count > 1 || ctx.ins.control(11) > 0. {
        count
    } else {
        0
    }
}

impl ResonatorVoice {
    fn enter(&mut self, model: u32, voices: u32, ctx: &mut ProcessCtx<'_>) {
        self.model = model;
        self.voices = voices;
        if voices != 0 {
            poly::Part::reset(ctx);
            return;
        }
        match model {
            1 => self.string.reset(ctx.audio.sample_rate as f32),
            2 | 3 => self.sympathetic.reset(ctx),
            5 => self.reverb.reset(&mut self.string, ctx),
            4 => self.fm.reset(ctx.audio.sample_rate as f32),
            _ => {
                self.modal = Resonator::zeroed();
                let _ = self.modal.init(ctx);
            }
        }
    }
}

impl Unit for ResonatorVoice {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.enter(selected_model(ctx), selected_voices(ctx), ctx);
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = selected_model(ctx);
        self.chord = sympathetic::select_chord(ctx.ins.control(3), self.chord);
        let voices = selected_voices(ctx);
        if model != self.model || voices != self.voices {
            self.enter(model, voices, ctx);
        }
        if voices != 0 {
            poly::Part::render(ctx, voices, model, self.chord);
            return DoneAction::Nothing;
        }
        match model {
            1 => self.string.render(ctx),
            2 | 3 => self
                .sympathetic
                .render(ctx, (model == 3).then_some(self.chord)),
            4 => self.fm.render(ctx),
            5 => self.reverb.render(&mut self.string, ctx),
            _ => return self.modal.process(ctx),
        }
        DoneAction::Nothing
    }
}
