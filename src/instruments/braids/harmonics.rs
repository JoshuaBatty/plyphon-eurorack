//! HARM sums twelve integer sine partials at 48 kHz and interpolates to 96 kHz.

use super::digital::{controls, increment, sine};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const RATE: f64 = 96_000.;
const PARTIALS: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Harmonics {
    remaining: f64,
    gain: [i32; PARTIALS],
    target: [i32; PARTIALS],
    phase: u32,
    increment: u32,
    pitch: i32,
    previous: i32,
    output: i32,
    split_reset: i32,
    frame: u32,
    sync_cursor: u32,
    sync_bits: u32,
    pending: u32,
}

impl Harmonics {
    fn update(&mut self, (pitch, timbre, color): (i32, i32, i32)) {
        self.pitch = if self.pitch > 90 * 128 && pitch > 90 * 128 {
            (self.pitch + pitch) >> 1
        } else {
            pitch
        };
        self.increment = increment(self.pitch, RATE) << 1;
        let peak = (PARTIALS as i32 * timbre) >> 7;
        let second_peak = (peak >> 1) + PARTIALS as i32 * 128;
        let second_amount = (color * color) >> 15;
        let root = (color >> 6).min(511 - (color >> 6));
        let width = ((root * root) >> 10).pow(2) + 4;
        let mut total = 0;
        for (i, target) in self.target.iter_mut().enumerate() {
            let x = i as i32 * 256;
            let peak_gain = |center, amplitude| {
                let d: i32 = x - center;
                amplitude * 128 / (128 + d * d / width)
            };
            *target = peak_gain(peak, 32768) + peak_gain(second_peak, second_amount);
            total += *target;
        }
        let attenuation = i32::MAX / total;
        for (i, gain) in self.target.iter_mut().enumerate() {
            *gain = if (self.increment >> 16) * (i as u32 + 1) > 0x4000 {
                0
            } else {
                (*gain * attenuation) >> 16
            };
        }
    }

    fn sample(&self, phase: u32) -> i32 {
        self.gain
            .iter()
            .enumerate()
            .map(|(i, gain)| (sine(phase.wrapping_mul(i as u32 + 1)) * gain) >> 15)
            .sum::<i32>()
            .clamp(-32767, 32767)
    }

    fn tick(&mut self, knobs: (i32, i32, i32), next_edge: impl FnOnce() -> Option<bool>) {
        if self.frame == 0 {
            self.update(knobs);
            self.sync_cursor = 0;
            self.sync_bits = 0;
        }
        self.sync_bits |= self.pending << self.frame;
        if self.frame & 1 == 0 {
            // A true first flag short-circuits the pair. The cursor can then
            // trail the output until the next group of 24 native samples.
            let first = self.sync_bits & (1 << self.sync_cursor) != 0;
            self.sync_cursor += if first { 1 } else { 2 };
            let last = self.sync_cursor - 1;
            self.split_reset = i32::MIN;
            let reset = if last <= self.frame {
                self.sync_bits & (1 << last) != 0
            } else if let Some(edge) = next_edge() {
                edge
            } else {
                // The midpoint is due before the next callback. Keep the reset
                // value in case the second sample brings a rising edge.
                self.split_reset = self.sample(0);
                false
            };
            self.phase = if reset {
                0
            } else {
                self.phase.wrapping_add(self.increment)
            };
            let value = self.sample(self.phase);
            for (gain, target) in self.gain.iter_mut().zip(&self.target) {
                *gain += (target - *gain) >> 8;
            }
            self.output = (self.previous + value) >> 1;
            self.previous = value;
        } else {
            if self.pending != 0 && self.split_reset != i32::MIN {
                self.phase = 0;
                self.previous = self.split_reset;
            }
            self.output = self.previous;
        }
        self.pending = 0;
        self.frame = (self.frame + 1) % 24;
    }

    pub(super) fn native(
        &mut self,
        knobs: (i32, i32, i32),
        reset: bool,
        next_edge: impl FnOnce() -> Option<bool>,
    ) -> i32 {
        self.pending |= u32::from(reset);
        self.tick(knobs, next_edge);
        self.output
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>, last_gate: &mut f32) {
        let knobs = controls(ctx);
        let rate = ctx.audio.sample_rate.max(1.);
        let gates = ctx.ins.audio(4);
        let dc = ctx.ins.control(4);
        let gate = |i| gates.get(i).copied().unwrap_or(dc);
        let output = ctx.outs.audio(0);
        let frames = output.len();
        for (i, sample) in output.iter_mut().enumerate() {
            let high = gate(i);
            self.pending |= u32::from(high > 0. && *last_gate <= 0.);
            *last_gate = high;
            let mut left = RATE;
            let mut sum = 0.;
            while left > 0. {
                // Time of this native sample's start within the host frame.
                let offset = RATE - left;
                let (tick, width) =
                    crate::dsp::held_sample_width(&mut self.remaining, rate, &mut left);
                if tick {
                    self.tick(knobs, || following_edge(i, frames, offset, rate, gate));
                }
                sum += width * f64::from(self.output);
            }
            *sample = (sum / (RATE * 32768.)) as f32;
        }
    }
}

/// Locates a sync transition in the second native sample of an interpolation pair.
pub(super) fn following_edge(
    i: usize,
    frames: usize,
    offset: f64,
    rate: f64,
    gate: impl Fn(usize) -> f32,
) -> Option<bool> {
    let next = i.saturating_add(((offset + rate) / RATE) as usize);
    let rose = (i + 1..=next.min(frames - 1)).any(|j| gate(j) > 0. && gate(j - 1) <= 0.);
    (rose || next < frames).then_some(rose)
}
