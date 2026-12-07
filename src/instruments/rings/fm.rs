//! Two-operator FM voice with the Rings three-band excitation follower.

use crate::dsp::{limit_pickups, lookup_pitch_ratio, table, FM_RATIOS};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const SINE: &[u8; 4097 * 4] = include_bytes!("tables/fm-sine.f32le");
const TURN: f32 = 4294967296.;

fn sine_fm(phase: u32, modulation: f32) -> f32 {
    let offset = ((modulation + 4.) * 536870912.) as i64 as u32;
    let phase = phase.wrapping_add(offset << 3);
    let i = (phase >> 20) as usize;
    let at = |i: usize| f32::from_le_bytes(SINE[4 * i..4 * i + 4].try_into().unwrap());
    at(i) + (at(i + 1) - at(i)) * ((phase << 12) as f32 / TURN)
}

fn slope(value: &mut f32, target: f32, attack: f32, decay: f32) {
    *value += (target - *value) * if target > *value { attack } else { decay };
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Follower {
    // Chamberlin filters at the high and low band splits.
    filters: [[f32; 2]; 2],
    cutoff: [f32; 2],
    detector: [f32; 3],
    attack: [f32; 3],
    decay: [f32; 3],
    centroid: f32,
}

impl Follower {
    fn configure(&mut self, rate: f32) {
        let [low, mid, high] = [8., 160., 1600.].map(|hz| hz / rate);
        self.cutoff = [high, mid].map(|f| std::f32::consts::TAU * f.min(0.158));
        self.attack = [mid, (mid * high).sqrt(), (high * 0.5).sqrt()];
        self.decay = [(mid * low).sqrt(), mid, self.attack[1]];
    }

    fn tick(&mut self, mut input: f32, scale: f32) -> [f32; 2] {
        let mut bands = [0.; 3];
        for (i, [lp, bp]) in self.filters.iter_mut().enumerate() {
            let f = self.cutoff[i];
            let notch = input - *bp * 2.;
            *lp += f * *bp;
            let hp = notch - *lp;
            *bp += f * hp;
            bands[2 - i] = hp;
            input = *lp;
        }
        bands[0] = input;
        for (i, band) in bands.into_iter().enumerate() {
            slope(
                &mut self.detector[i],
                band.abs(),
                self.attack[i],
                self.decay[i],
            );
        }
        let [bass, mid, high] = self.detector;
        let level = bass + mid + high;
        slope(
            &mut self.centroid,
            (mid * 0.5 + high) / (level + 0.001),
            0.05 * scale,
            0.001 * scale,
        );
        [level, self.centroid * (2. * level * (2. - level))]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Fm {
    follower: Follower,
    phase: [u32; 2],
    // Carrier and modulator increments, brightness and signed feedback.
    value: [f32; 4],
    step: [f32; 4],
    envelope: [f32; 2],
    decay: [f32; 2],
    envelope_amount: f32,
    negative_feedback: f32,
    previous: f32,
    fm_amount: f32,
    gain: f32,
    peak: f32,
    gate: f32,
    remaining: u32,
}

impl Fm {
    pub(super) fn reset(&mut self, rate: f32) {
        *self = Self::zeroed();
        self.value = [220. / rate, 220. / rate, 0.5, 0.];
        self.follower.configure(rate);
        self.peak = 0.5;
    }

    pub(super) fn configure(&mut self, rate: f32, period: u32, controls: [f32; 5]) {
        let [frequency, ratio, brightness, damping, position] = controls;
        let interval = table(FM_RATIOS, ratio * 128.);
        let carrier = frequency / rate;
        let feedback = (position - 0.5) * 2.;
        self.envelope_amount = ((1. - damping) * 10.).min(1.);
        self.decay = [96., 84.].map(|range| {
            let rt60 = 0.1 * lookup_pitch_ratio(damping * range) * rate;
            1. - 0.001_f32.powf(1. / rt60)
        });
        self.negative_feedback = feedback.min(0.).powi(2) * 0.5;
        let target = [
            carrier,
            (carrier * lookup_pitch_ratio(interval)).min(0.5),
            brightness,
            feedback,
        ];
        self.step = std::array::from_fn(|i| (target[i] - self.value[i]) / period as f32);
    }

    pub(super) fn tick(&mut self, input: f32, trigger: bool, scale: f32) -> [f32; 2] {
        if trigger {
            self.envelope = [1.; 2];
        }
        let [level, color] = self.follower.tick(input, scale);
        slope(&mut self.envelope[0], level, 0.05 * scale, self.decay[0]);
        slope(&mut self.envelope[1], color, 0.01 * scale, self.decay[1]);
        for (v, step) in self.value.iter_mut().zip(self.step) {
            *v += step;
        }
        let [carrier, modulator, brightness, feedback] = self.value;
        let bright = brightness * brightness * 2.;
        let low = (bright - 1.).max(0.);
        let high = bright.min(1.);
        let envelope = 0.5 + self.envelope_amount * (self.envelope[1] - 0.5);
        let amount = 2. * (low + high * envelope);
        let slew = scale * (0.005 + high * 0.015);
        self.fm_amount += (amount - self.fm_amount).clamp(-slew, slew);
        self.phase[1] = self.phase[1].wrapping_add(
            (TURN * modulator * (1. + self.previous * self.negative_feedback)) as u32,
        );
        self.phase[0] = self.phase[0].wrapping_add((TURN * carrier) as u32);
        let modulator = sine_fm(
            self.phase[1],
            0.25 * feedback.max(0.).powi(2) * self.previous,
        );
        let carrier = sine_fm(self.phase[0], self.fm_amount * modulator);
        self.previous += (carrier - self.previous) * (0.1 * scale);
        let gain = 1. + self.envelope_amount * (self.envelope[0] - 1.);
        self.gain += (gain - self.gain) * ((0.005 + 0.045 * self.fm_amount) * scale);
        [
            (carrier + 0.5 * modulator) * self.gain,
            0.5 * modulator * self.gain,
        ]
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate as f32;
        let scale = (48000. / rate).min(2.);
        let controls = std::array::from_fn(|i| {
            let value = ctx.ins.control(i + 2);
            let fallback = [220., 0.25, 0.5, 0.3, 0.25][i];
            let value = if value.is_finite() { value } else { fallback };
            if i == 0 {
                value.clamp(8., 16000.)
            } else {
                value.clamp(0., 1.)
            }
        });
        let period = (rate / 2000.).round().max(1.) as u32;
        let internal = ctx.ins.control(8) >= 0.5;
        let input = ctx.ins.audio(0);
        let input_dc = ctx.ins.control(0);
        let gate = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let Some((main, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        for (i, (main, aux)) in main.iter_mut().zip(aux).enumerate() {
            if self.remaining == 0 {
                self.configure(rate, period, controls);
                self.remaining = period;
            }
            self.remaining -= 1;
            let g = gate.get(i).copied().unwrap_or(gate_dc);
            let trigger = internal && g > 0. && self.gate <= 0.;
            self.gate = g;
            let x = input.get(i).copied().unwrap_or(input_dc);
            let raw = self.tick(if x.is_finite() { x } else { 0. }, trigger, scale);
            [*main, *aux] = limit_pickups(raw, &mut self.peak, 0.7);
        }
    }
}
