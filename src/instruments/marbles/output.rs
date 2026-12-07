//! Clocked output, shift register history and phase-dependent glide.
use super::{clock::beta_sample, next_word, scale::Scale, RandomLoop, WORD_RANGE};
use crate::dsp::{lookup_pitch_ratio, table};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Sequence {
    loop_buffer: RandomLoop,
    history: [f32; 16],
    head: u32,
    read: u32,
    written: u32,
}

impl Sequence {
    pub(super) fn start(&mut self, seed: &mut u32) {
        self.loop_buffer.init::<true>(*seed);
        *seed = self.loop_buffer.seed;
        self.written = 16;
    }

    pub(super) fn reset(&mut self, length: u32) {
        self.loop_buffer.step = length - 1;
    }

    pub(super) fn draw(
        &mut self,
        seed: &mut u32,
        settings: &Settings,
        register: Option<f32>,
    ) -> f32 {
        self.loop_buffer.seed = *seed;
        self.loop_buffer.step %= settings.length;
        let (written, read) =
            self.loop_buffer
                .advance::<true>(settings.memory, settings.length, register);
        *seed = self.loop_buffer.seed;
        self.written = written.unwrap_or(16);
        self.read = read;
        let raw = self.loop_buffer.values[read as usize];
        let sample = if raw >= 1.0 {
            raw - 1.0
        } else if register.is_some() {
            0.5
        } else {
            raw
        };
        self.history[self.head as usize] = sample;
        self.head = (self.head + 1) % 16;
        sample
    }

    pub(super) fn rewrite(&mut self, input: f32) -> f32 {
        if self.written < 16 {
            self.loop_buffer.values[self.written as usize] = 1.0 + input;
        }
        let raw = self.loop_buffer.values[self.read as usize];
        let sample = if raw >= 1.0 { raw - 1.0 } else { 0.5 };
        self.history[((self.head + 15) % 16) as usize] = sample;
        sample
    }

    pub(super) fn replay(&self, shift: usize, hash: u32) -> f32 {
        let value = self.history[(self.head as usize + 15 - shift) % 16];
        if hash == 0 {
            value
        } else {
            next_word((value * WORD_RANGE) as u32 ^ hash) as f32 / WORD_RANGE
        }
    }
}

#[derive(Copy, Clone)]
pub(super) struct Settings {
    pub spread: f32,
    pub bias: f32,
    pub steps: f32,
    pub range: usize,
    pub transpose: f32,
    pub memory: f32,
    pub length: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Output {
    previous_phase: f32,
    voltage: f32,
    quantized: f32,
    level: [u32; 7],
    ramp_start: f32,
    ramp_value: f32,
    filtered: f32,
    lag_phase: f32,
    reacquire: u32,
    target_steps: f32,
    steps: f32,
    steps_increment: f32,
    steps_remaining: u32,
}

impl Output {
    pub(super) fn reset_scale(&mut self, index: usize) {
        self.level[index] = 0;
    }

    pub(super) fn advance_steps(&mut self, target: f32, control_period: u32) {
        if self.target_steps != target {
            self.target_steps = target;
            self.steps_remaining = control_period;
            self.steps_increment = (target - self.steps) / control_period as f32;
        }
        if self.steps_remaining > 0 {
            self.steps_remaining -= 1;
            self.steps += self.steps_increment;
            if self.steps_remaining == 0 {
                self.steps = target;
            }
        }
    }

    pub(super) fn wraps(&self, phase: f32) -> bool {
        phase < self.previous_phase
    }

    pub(super) fn reacquiring(&mut self, tick: bool) -> bool {
        if tick && self.reacquire > 0 {
            self.reacquire -= 1;
            true
        } else {
            false
        }
    }

    pub(super) fn acquire(
        &mut self,
        u: f32,
        settings: &Settings,
        register: bool,
        scale: &Scale,
        index: usize,
        edge: bool,
    ) {
        if edge {
            self.ramp_start = self.ramp_value;
        }
        self.voltage = if register {
            if edge {
                self.reacquire = 20;
            }
            10.0 * (u - 0.5) + settings.transpose
        } else {
            let spread = settings.spread;
            let bias = settings.bias;
            let degenerate = (1.25 - spread * 25.0).clamp(0.0, 1.0);
            let bernoulli = (spread * 25.0 - 23.75).clamp(0.0, 1.0);
            let mut v = beta_sample(u, spread, bias);
            v += degenerate * (bias - v);
            v += bernoulli * (if u >= 1.0 - bias { 0.999999 } else { 0.0 } - v);
            let (gain, offset) = [(2.0, 0.0), (5.0, 0.0), (10.0, -5.0)][settings.range];
            v * gain + offset
        };
        self.quantized = scale.quantize(self.voltage, self.steps, &mut self.level[index]);
    }

    pub(super) fn sample(&mut self, phase: f32) -> f32 {
        self.previous_phase = phase;
        if self.steps >= 0.5 {
            return self.quantized;
        }
        let smooth = 1.0 - 2.0 * self.steps;
        let difference = phase - self.lag_phase;
        self.lag_phase = phase;
        let mut frequency = (difference + f32::from(difference < 0.0)) * 0.25;
        frequency = (frequency * lookup_pitch_ratio(84.0 * (1.0 - smooth))).min(1.0);
        if smooth <= 0.05 {
            frequency += 20.0 * (0.05 - smooth) * (1.0 - frequency);
        }
        self.filtered += (self.voltage - self.filtered) * frequency;
        let warped = table(
            include_bytes!("tables/raised-cosine.f32le"),
            phase.clamp(0.0, 1.0) * 256.0,
        );
        let mix = ((1.0 - smooth) * 5.0).clamp(0.0, 1.0);
        let t = warped + (phase - warped) * mix;
        self.ramp_value = self.ramp_start + (self.voltage - self.ramp_start) * t;
        self.filtered + (self.ramp_value - self.filtered) * ((smooth - 0.6) * 5.0).clamp(0.0, 1.0)
    }
}
