//! Stereo delay and crossfaded loop reader from the Clouds looping sample player.

use crate::dsp::semitones_to_ratio;
use bytemuck::{Pod, Zeroable};

pub(crate) struct Settings {
    max_delay: u32,
    splice: f32,
    slew: f32,
    position: f32,
    length: f32,
    speed: f32,
}

impl Settings {
    pub(crate) fn new(rate: f32, frames: usize, position: f32, size: f32, pitch: f32) -> Self {
        // The original 32 kHz engine reserves 64 samples for the loop splice.
        let splice = (rate * 0.002).round().clamp(1., (frames / 2).max(1) as f32);
        let max_delay = frames.saturating_sub(splice as usize).max(1) as u32;
        let slew = -((-0.00005_f64).ln_1p() * 32000. / f64::from(rate)).exp_m1();
        let size = if size.is_finite() {
            size.clamp(0., 1.)
        } else {
            0.
        };
        Self {
            max_delay,
            splice,
            slew: slew as f32,
            position: if position.is_finite() { position } else { 0. },
            length: (0.01 + 0.99 * size * size * size) * max_delay as f32,
            speed: if pitch.is_finite() {
                semitones_to_ratio(pitch.clamp(-36., 36.))
            } else {
                1.
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct LoopingDelay {
    delay: f32,
    phase: f32,
    loop_point: f32,
    duration: f32,
    reset: f32,
    tail_start: f32,
    tail_duration: f32,
    tap: u32,
    elapsed: u32,
}

impl LoopingDelay {
    pub(crate) fn tick(
        &mut self,
        buffer: &[f32],
        head: u32,
        recorded: u32,
        p: &Settings,
        frozen: bool,
        trigger: bool,
    ) -> [f32; 2] {
        let read = |delay| read_tape(buffer.as_chunks::<2>().0, head, recorded, delay);
        self.elapsed += 1;
        if self.elapsed > p.max_delay {
            self.tap = 0;
            self.elapsed = 0;
        }
        if trigger {
            self.tap = if self.elapsed > 2 * p.splice as u32 {
                self.elapsed
            } else {
                0
            };
            self.elapsed = 0;
            self.reset = self.phase;
            self.phase = 0.;
        }
        if !frozen {
            let target = if self.tap == 0 {
                p.position * p.max_delay as f32
            } else {
                self.tap as f32
            };
            self.delay += p.slew * (target - self.delay);
            self.phase = 0.;
            return read(self.delay);
        }

        let speed = if self.tap == 0 { p.speed } else { 1. };
        if self.phase >= self.duration || self.phase == 0. {
            if self.phase >= self.duration {
                self.reset = self.duration;
            }
            self.tail_start = self.duration - self.reset.min(self.duration) + self.loop_point;
            self.phase = 0.;
            self.tail_duration = p.splice.min(p.splice * speed);
            self.duration = if self.tap == 0 {
                p.length
            } else {
                self.tap as f32
            };
            let point = p.position * p.max_delay as f32 * (15. / 16.) + p.splice;
            self.loop_point = point.min(p.max_delay as f32 - self.duration);
        }
        self.phase += speed;
        let mut pair = read(self.duration - self.phase + self.loop_point);
        if self.phase < self.tail_duration {
            let gain = self.phase / self.tail_duration;
            let tail = read(self.tail_start - self.phase);
            for (sample, tail) in pair.iter_mut().zip(tail) {
                *sample = *sample * gain + tail * (1. - gain);
            }
        }
        pair
    }
}

fn read_tape(buffer: &[[f32; 2]], head: u32, recorded: u32, delay: f32) -> [f32; 2] {
    // Keep the original twelve-bit fractional address even on long host buffers.
    let address = ((i64::from(head) - 4) << 12) - (delay * 4096.) as i64;
    let mut i = (address >> 12).rem_euclid(buffer.len() as i64) as usize;
    let t = (address & 4095) as f32 / 4096.;
    let [xm1, x0, x1, x2] = std::array::from_fn(|_| {
        let sample = if i < recorded as usize {
            buffer[i]
        } else {
            [0.; 2]
        };
        i += 1;
        if i == buffer.len() {
            i = 0;
        }
        sample
    });
    std::array::from_fn(|ch| {
        let c = (x1[ch] - xm1[ch]) * 0.5;
        let v = x0[ch] - x1[ch];
        let w = c + v;
        let a = w + v + (x2[ch] - x0[ch]) * 0.5;
        (((a * t) - (w + a)) * t + c) * t + x0[ch]
    })
}
