//! The two oversampled FM oscillators and moving stereo pickups in Ominous.

use super::{
    body::Settings,
    sources::{number, Envelope, Knobs},
};
use crate::dsp::{filter::Filter, table, FM_RATIOS, FM_SINE};
use bytemuck::{Pod, Zeroable};

const PITCH: &[u8; 768 * 4] = include_bytes!("tables/fm-pitch.f32le");
const DETUNE: &[u8; 65 * 4] = include_bytes!("tables/fm-detune.f32le");
const FIR: &[u8; 101 * 4] = include_bytes!("tables/fm-fir.f32le");

fn pitch_lookup(note: f32, offset: usize) -> f32 {
    let pitch = ((note * 256.) as i32 - 20480).clamp(-32768, 32767) + 32768;
    number(PITCH, offset + (pitch >> 8) as usize) * number(PITCH, 512 + (pitch & 255) as usize)
}

fn sine(i: usize, fraction: f32) -> f32 {
    let a = number(FM_SINE, i);
    let b = number(FM_SINE, (i + 1) & 4095);
    a + (b - a) * fraction
}

fn sine_fm(phase: u32, modulation: f32) -> f32 {
    let phase = phase.wrapping_add((modulation * 2147483648.) as i64 as u32);
    sine((phase >> 20) as usize, (phase << 12) as f32 / 4294967296.)
}

fn sine_cycles(cycles: f32) -> f32 {
    let index = cycles.fract() * 4096.;
    sine(index as usize, index.fract())
}

// Chamberlin low-pass filters precede the FIR and shade the rear pickup.
fn low_pass(state: &mut [f32; 2], x: f32, frequency: f32, damping: f32) -> f32 {
    let notch = x - state[1] * damping;
    state[0] += frequency * state[1];
    state[1] += frequency * (notch - state[0]);
    state[0]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Oscillator {
    phase: [u32; 2],
    increment: [u32; 2],
    modulation: f32,
    modulation_step: f32,
    attenuation: f32,
    previous: f32,
    external: f32,
    antialias: [f32; 2],
    history: [f32; 128],
    head: u32,
    amplitude: f32,
    amplitude_target: f32,
    filter: Filter,
    rear: [f32; 2],
    angle: f32,
    pan: [f32; 2],
    pan_step: [f32; 2],
    back: f32,
}

impl Oscillator {
    fn tune(&mut self, note: f32, ratio: f32, amount: f32, feedback: f32) {
        let interval = table(FM_RATIOS, ratio * 128.);
        self.increment = [note, note + interval].map(|pitch| pitch_lookup(pitch, 0) as u32);
        self.modulation_step = (amount - self.modulation) / 128.;
        let brightness = (note + interval * 0.75 - 60. + feedback * 24.).max(0.);
        self.attenuation = (1. - brightness * brightness * 0.0015).max(0.);
    }

    fn rotate(&mut self, pos: f32, index: usize) {
        self.angle += pos * pos * 0.001 * [1., 1.123456][index];
        self.angle = self.angle.fract();
        let distance = pos * (2. - pos);
        let x = distance * sine_cycles(self.angle) + [-0.7, 0.7][index] * (1. - distance);
        let y = distance * sine_cycles(self.angle + 0.25);
        self.back = (1. + y) * 0.5 * distance;
        self.pan_step =
            std::array::from_fn(|i| (sine_cycles(([1., 3.][i] + x) * 0.125) - self.pan[i]) / 16.);
    }

    fn sample(&mut self, external: f32, feedback: f32) -> f32 {
        let external_step = (external - self.external) / 8.;
        for _ in 0..8 {
            self.modulation += self.modulation_step;
            self.phase[0] = self.phase[0].wrapping_add(self.increment[0]);
            self.phase[1] = self.phase[1].wrapping_add(self.increment[1]);
            let modulator = sine_fm(self.phase[1], feedback * self.previous);
            self.previous = sine_fm(
                self.phase[0],
                self.attenuation * (modulator * self.modulation + self.external),
            );
            self.external += external_step;
            // 2 sin(pi * 0.1) at the oversampled rate.
            self.history[self.head as usize] =
                low_pass(&mut self.antialias, self.previous, 0.618034, 2.);
            self.head = self.head.wrapping_sub(1) & 127;
        }
        (0..101)
            .map(|i| self.history[(self.head as usize + 1 + i) & 127] * number(FIR, i))
            .sum()
    }

    fn spatialize(&mut self, sample: f32) -> [f32; 2] {
        // 2 sin(pi * 0.05) at the native rate.
        let rear = low_pass(&mut self.rear, sample, 0.31286895, 1.);
        let source = sample + self.back * (rear - sample);
        for (gain, step) in self.pan.iter_mut().zip(self.pan_step) {
            *gain += step;
        }
        let [l, r] = self.pan.map(|gain| gain * source);
        [(l + r) * 0.5, (l - r) * 0.5 / 0.7]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Ominous {
    oscillators: [Oscillator; 2],
    envelope: Envelope,
    level: f32,
    level_target: f32,
    level_step: f32,
    damping: f32,
    vca: f32,
    feedback_state: f32,
    feedback: f32,
    filter_mix: [f32; 3],
}

impl Ominous {
    pub(super) fn reset(&mut self) {
        *self = Self::zeroed();
        self.envelope.reset();
    }

    fn configure(&mut self, s: Settings, k: Knobs, gates: [bool; 3]) {
        let shape = k.envelope;
        let (decay, sustain) = if shape < 0.4 {
            ((shape * 0.625 + 0.2) * 1.8, 0.)
        } else if shape < 0.6 {
            (0.8, (shape - 0.4) * 5.)
        } else {
            (((1. - shape) * 0.75 + 0.15) * 1.8, 1.)
        };
        self.level = self.level_target;
        self.level_target =
            self.envelope.adsr(0., decay, sustain, gates) + (2. * k.strength - 1.).max(0.);
        self.level_step = (self.level_target - self.level) / 16.;
        self.damping += 0.1 * (s.damping - self.damping);
        self.vca = 1. + self.damping.powi(4) * 0.5;
        let note = 69. + 12. * (s.frequency / 440.).log2();
        let cutoff = 12.
            + s.brightness * 140.
            + (1.1 * self.damping).min(0.99) * self.level_target * 120.
            + 0.5 * (note - 64.);
        let cutoff = pitch_lookup(cutoff.max(-12.), 256);
        let q = 1.72 - (s.geometry - 0.6).powi(2) * 2.;
        let mode = 2. * s.geometry;
        self.filter_mix = [
            if mode < 1. { -mode } else { mode - 2. },
            (mode - 1.).max(0.),
            (1. - mode).max(0.),
        ];
        self.feedback_state += 0.01 * (k.friction - self.feedback_state);
        self.feedback = self.feedback_state * (0.25 + 0.15 * k.signature);
        let depth = 2. - k.signature * self.feedback_state;
        for (i, osc) in self.oscillators.iter_mut().enumerate() {
            let (detune, ratio, amount) = if i == 0 {
                (0., k.flow, k.air)
            } else {
                (table(DETUNE, k.bow * 64.), k.shape, k.timbre)
            };
            osc.amplitude_target = [k.blow, k.strike][i];
            osc.tune(note - 36. + detune, ratio, depth * amount, self.feedback);
            let f = cutoff * [1., 1.1][i];
            let f2 = f * f;
            // stmlib's fast fifth-order tangent approximation.
            let g = f * (std::f32::consts::PI + f2 * (10.108046 + 55.78739 * f2));
            osc.filter.configure(g, q * [1., 1.25][i]);
            osc.rotate(s.position, i);
        }
    }

    pub(super) fn sample(
        &mut self,
        s: Settings,
        k: Knobs,
        gates: [bool; 3],
        [strike, blow]: [f32; 2],
        tick: u32,
    ) -> [f32; 3] {
        if tick == 0 {
            self.configure(s, k, gates);
        }
        let mut out = [0.; 3];
        for (i, osc) in self.oscillators.iter_mut().enumerate() {
            let wave = osc.sample([blow, strike][i], self.feedback);
            osc.amplitude += 0.01 * (osc.amplitude_target - osc.amplitude);
            let sample = wave * osc.amplitude;
            out[0] += sample;
            let (hp, bp, lp) = osc.filter.multimode(sample);
            let [h, b, l] = self.filter_mix;
            let filtered = h * hp + b * bp + l * lp;
            let [center, side] = osc.spatialize(filtered * (self.level * self.vca).min(1.));
            out[1] += center;
            out[2] += side;
        }
        self.level += self.level_step;
        out
    }
}
