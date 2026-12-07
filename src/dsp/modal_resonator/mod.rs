//! Modal voice from Émilie Gillet's Rings. Each partial has a two-integrator
//! band-pass filter. The pickup position weights the partials before they are
//! sent to the odd and even outputs.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};
use std::f32::consts::PI;

const MODES: usize = 60;
const STIFFNESS: &[u8; 257 * 4] = include_bytes!("tables/stiffness.f32le");
const DECAY: &[u8; 257 * 4] = include_bytes!("tables/decay.f32le");

use crate::dsp::filter::Filter;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Resonator {
    modes: [Filter; MODES],
    exciter: Filter,
    position: f32,
    gate: f32,
    peak: f32,
}

/// Tuning and losses for successive partials in the two modal resonators.
pub(crate) fn partials(
    frequency: f32,
    structure: f32,
    brightness: f32,
    damping: f32,
) -> impl Iterator<Item = (f32, f32, f32)> {
    let mut stiffness = crate::dsp::table(STIFFNESS, structure * 256.);
    let mut q = 500.0 * crate::dsp::table(DECAY, damping * 256.);
    let brightness = brightness * (1.0 - 0.2 * (1.0 - structure).powi(8));
    let mut loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
    let loss_rate = structure * (2.0 - structure) * 0.1;
    let mut stretch = 1.0;
    let mut harmonic = frequency;
    std::iter::from_fn(move || {
        let partial = harmonic * stretch;
        let x = PI * partial.min(0.49);
        let g = x * (1.0 + x * x * (0.326 + 0.1823 * x * x));
        let resonance = 1. + partial.min(0.49) * q;
        stretch += stiffness;
        stiffness *= if stiffness < 0.0 { 0.93 } else { 0.98 };
        harmonic += frequency;
        loss += loss_rate * (1.0 - loss);
        q *= loss;
        Some((partial, g, resonance))
    })
}

/// Pickup weights for successive modes, starting with the fundamental.
pub(crate) fn weights(position: f32) -> impl Iterator<Item = f32> {
    let phase = position - 0.25;
    let (phase, sign) = if phase < 0.0 {
        (-phase, 16.0)
    } else if phase > 0.5 {
        (phase - 0.5, 16.0)
    } else {
        (phase, -16.0)
    };
    let coefficient = sign * phase * (1.0 - 2.0 * phase);
    let mut y0 = 0.5;
    let mut y1 = coefficient * 0.25;
    std::iter::from_fn(move || {
        let value = y0 + 0.5;
        (y0, y1) = (coefficient * y0 - y1, y0);
        Some(value)
    })
}

impl Resonator {
    pub(crate) fn configure(
        &mut self,
        frequency: f32,
        structure: f32,
        brightness: f32,
        damping: f32,
        resolution: usize,
    ) -> usize {
        let mut count = 0;
        for (i, (mode, (partial, g, q))) in self
            .modes
            .iter_mut()
            .take(resolution)
            .zip(partials(
                frequency,
                structure,
                brightness * brightness,
                damping,
            ))
            .enumerate()
        {
            if partial < 0.49 {
                count = i + 1;
            }
            mode.configure(g, q);
        }
        count.next_multiple_of(2)
    }

    pub(crate) fn pickups(&mut self, excitation: f32, position: f32, count: usize) -> [f32; 2] {
        let mut pair = [0.0; 2];
        for (index, (filter, amplitude)) in self.modes[..count]
            .iter_mut()
            .zip(weights(position))
            .enumerate()
        {
            pair[index % 2] += amplitude * filter.tick(excitation * 0.125).0;
        }
        pair
    }
}

impl Unit for Resonator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.peak = 0.5;
        ctx.outs.audio(0).fill(0.0);
        ctx.outs.audio(1).fill(0.0);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let control = |index, default: f32, min, max| {
            let value = ctx.ins.control(index);
            if value.is_finite() {
                value.clamp(min, max)
            } else {
                default
            }
        };
        let frequency = control(2, 220.0, 8.0, 16000.0) / ctx.audio.sample_rate as f32;
        let structure = control(3, 0.25, 0.0, 1.0);
        let brightness = control(4, 0.5, 0.0, 1.0);
        let damping = control(5, 0.3, 0.0, 1.0);
        let subtract_contact = |mute: f32| (damping - mute.max(0.)).max(0.);
        let (contact, mut damped) = if ctx.ins.len() == 8 {
            (ctx.ins.audio(7), subtract_contact(ctx.ins.control(7)))
        } else {
            (&[][..], damping)
        };
        let position = control(6, 0.25, 0.0, 1.0);
        let mut count = self.configure(frequency, structure, brightness, damped, MODES);
        let cutoff = brightness * (2.0 - brightness);
        let external_cutoff = 0.4 * ((cutoff - 1.0) * 9.0).exp2();
        let strike_cutoff = (frequency * ((cutoff - 0.5) * 8.0).exp2()).clamp(0.00001, 0.499);
        let impulse = 0.25 * (2.0 * strike_cutoff * strike_cutoff).exp2() / strike_cutoff;
        let audio = ctx.ins.audio(0);
        let audio_dc = ctx.ins.control(0);
        let gates = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let Some((odd, even)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        let step = (position - self.position) / odd.len().max(1) as f32;
        for i in 0..odd.len() {
            if let Some(&mute) = contact.get(i) {
                let next = subtract_contact(mute);
                if next != damped {
                    damped = next;
                    count = self.configure(frequency, structure, brightness, damped, MODES);
                }
            }
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            let strike = gate > 0.0 && self.gate <= 0.0;
            self.gate = gate;
            let cutoff = if strike {
                strike_cutoff
            } else {
                external_cutoff
            };
            let f = PI * cutoff;
            self.exciter
                .configure(f * (1.0 + 0.3736 * f * f), if strike { 1.5 } else { 0.8 });
            let input = audio.get(i).copied().unwrap_or(audio_dc);
            let (_, excitation) = self.exciter.tick(
                if input.is_finite() { input } else { 0.0 } + if strike { impulse } else { 0.0 },
            );
            self.position += step;
            let pair = self.pickups(excitation, self.position, count);
            [odd[i], even[i]] = crate::dsp::limit_pickups(pair, &mut self.peak, 1.4);
        }
        self.position = position;
        DoneAction::Nothing
    }
}
