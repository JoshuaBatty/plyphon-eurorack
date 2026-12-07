//! Modal voice from Émilie Gillet's Rings. Each partial has a two-integrator
//! band-pass filter. The pickup position weights the partials before they are
//! sent to the odd and even outputs.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};
use std::f32::consts::PI;

const MODES: usize = 60;
const STIFFNESS: &[u8; 257 * 4] = include_bytes!("tables/stiffness.f32le");
const DECAY: &[u8; 257 * 4] = include_bytes!("tables/decay.f32le");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Filter {
    g: f32,
    r: f32,
    h: f32,
    state1: f32,
    state2: f32,
}

impl Filter {
    fn configure(&mut self, g: f32, q: f32) {
        self.g = g;
        self.r = 1.0 / q;
        self.h = 1.0 / (1.0 + self.r * g + g * g);
    }

    fn tick(&mut self, input: f32) -> (f32, f32) {
        let hp = (input - self.r * self.state1 - self.g * self.state1 - self.state2) * self.h;
        let bp = self.g * hp + self.state1;
        self.state1 = self.g * hp + bp;
        let lp = self.g * bp + self.state2;
        self.state2 = self.g * bp + lp;
        (bp, lp)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Resonator {
    modes: [Filter; MODES],
    exciter: Filter,
    position: f32,
    gate: f32,
    peak: f32,
}

impl Resonator {
    fn configure(
        &mut self,
        frequency: f32,
        structure: f32,
        brightness: f32,
        damping: f32,
    ) -> usize {
        let mut stiffness = crate::dsp::table(STIFFNESS, structure * 256.);
        let mut q = 500.0 * crate::dsp::table(DECAY, damping * 256.);
        let brightness = brightness * brightness * (1.0 - 0.2 * (1.0 - structure).powi(8));
        let mut loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let loss_rate = structure * (2.0 - structure) * 0.1;
        let mut stretch = 1.0;
        let mut harmonic = frequency;
        let mut count = 0;
        for (i, mode) in self.modes.iter_mut().enumerate() {
            let partial = harmonic * stretch;
            if partial < 0.49 {
                count = i + 1;
            }
            let x = PI * partial.min(0.49);
            let g = x * (1.0 + x * x * (0.326 + 0.1823 * x * x));
            mode.configure(g, 1.0 + partial.min(0.49) * q);
            stretch += stiffness;
            stiffness *= if stiffness < 0.0 { 0.93 } else { 0.98 };
            harmonic += frequency;
            loss += loss_rate * (1.0 - loss);
            q *= loss;
        }
        count.next_multiple_of(2)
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
        let position = control(6, 0.25, 0.0, 1.0);
        let count = self.configure(frequency, structure, brightness, damping);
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
            let phase = self.position - 0.25;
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
            let mut pair = [0.0; 2];
            for (index, filter) in self.modes[..count].iter_mut().enumerate() {
                let amplitude = y0 + 0.5;
                (y0, y1) = (coefficient * y0 - y1, y0);
                pair[index % 2] += amplitude * filter.tick(excitation * 0.125).0;
            }
            let [l, r] = pair.map(|x| 1.4 * x);
            let peak = l.abs().max(r.abs()).max((r - l).abs());
            self.peak += (peak - self.peak) * if peak > self.peak { 0.05 } else { 0.00002 };
            let limit = |x: f32| {
                let x = x * 0.8 / self.peak.max(1.0);
                x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
            };
            odd[i] = limit(l);
            even[i] = limit(r);
        }
        self.position = position;
        DoneAction::Nothing
    }
}
