//! Two overlapping tape windows aligned by the signs of the stereo sum.

use crate::dsp::semitones_to_ratio;
use bytemuck::{Pod, Zeroable};

/// Host timing and panel values shared by a block of stereo playback.
pub(crate) struct StretchSettings {
    rate: f32,
    scale: f32,
    position: f32,
    width: i32,
    pitch: f32,
}

impl StretchSettings {
    pub(crate) fn new(rate: f32, position: f32, size: f32, pitch: f32) -> Self {
        Self {
            rate,
            scale: (rate / 32000.).clamp(0.125, 6.),
            position,
            width: (4096. * semitones_to_ratio((size.clamp(0., 1.) - 1.) * 60.)) as i32,
            pitch: if pitch.is_finite() {
                pitch.clamp(-36., 36.)
            } else {
                0.
            },
        }
    }

    fn frames(&self, native: i32) -> i32 {
        (native as f32 * self.scale).round() as i32
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Window {
    start: i32,
    phase: u32,
    step: u32,
    envelope_step: f32,
    regenerated: u32,
}

impl Window {
    fn add(&mut self, tape: &[[f32; 2]], recorded: u32, out: &mut [f32; 2]) -> bool {
        if self.step == 0 {
            return false;
        }
        let whole = (self.phase >> 16) as i32;
        let env = whole as f32 * self.envelope_step;
        let gain = if env >= 1. { 2. - env } else { env };
        let frac = (self.phase & 65535) as f32 / 65536.;
        let frame = super::read_hermite(tape, recorded, self.start + whole, frac);
        for ch in 0..2 {
            out[ch] += frame[ch] * gain;
        }
        self.phase += self.step;
        if env >= 2. {
            self.step = 0;
        }
        let halfway = env >= 1. && self.regenerated == 0;
        self.regenerated |= u32::from(halfway);
        halfway
    }
}

// At most 2048 / 1.25 signs, rounded up to full words, cover the source.
// The destination spans two windows and has a guard word for unaligned reads.
const WORDS: usize = 52;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Search {
    source: [u32; WORDS],
    destination: [u32; 2 * WORDS + 1],
    start: [i32; 2],
    width: i32,
    stride: u32,
    words: u32,
    loaded: u32,
    candidate: u32,
    best: u32,
    score: u32,
}

impl Search {
    fn best_position(&self) -> i32 {
        self.start[1] + self.width / 2 + ((self.best * (self.stride >> 4)) >> 12) as i32
    }

    fn begin(&mut self, source: i32, target: i32, width: i32, stride: u32) {
        self.start = [source, target - width];
        self.width = width;
        self.stride = stride;
        let samples = ((width as u32) << 16).div_ceil(stride);
        self.words = samples.div_ceil(32).min(WORDS as u32);
        self.loaded = 0;
        self.candidate = 0;
        self.best = 0;
        self.score = 0;
    }

    fn advance(&mut self, tape: &[[f32; 2]], recorded: u32) {
        if self.loaded < 3 * self.words {
            // Capture one 32-bit word per sample. Pad the last word with zeros.
            let dest = self.loaded >= self.words;
            let word = if dest {
                self.loaded - self.words
            } else {
                self.loaded
            };
            let mut phase = 32 * u64::from(word) * u64::from(self.stride);
            let limit = (self.width as u64 * if dest { 2 } else { 1 }) << 16;
            let mut bits = 0;
            for _ in 0..32 {
                bits <<= 1;
                if phase < limit {
                    let index = self.start[usize::from(dest)] + (phase >> 16) as i32;
                    let [a, b] = super::samples::<2>(tape, recorded, index);
                    let t = (phase & 65535) as f32 / 65536.;
                    let l = a[0] + (b[0] - a[0]) * t;
                    let r = a[1] + (b[1] - a[1]) * t;
                    bits |= u32::from(l + r > 0.);
                }
                phase += u64::from(self.stride);
            }
            if dest {
                self.destination[word as usize] = bits;
            } else {
                self.source[word as usize] = bits;
            }
            self.loaded += 1;
            return;
        }
        // Retain the earliest maximum, including when a new window interrupts a search.
        for _ in 0..8 {
            if self.candidate >= 32 * self.words {
                break;
            }
            let offset = (self.candidate / 32) as usize;
            let shift = self.candidate % 32;
            let mut score = 0;
            for i in 0..self.words as usize {
                let bits = self.destination[offset + i] << shift
                    | self.destination[offset + i + 1]
                        .checked_shr(32 - shift)
                        .unwrap_or(0);
                score += (!(self.source[i] ^ bits)).count_ones();
            }
            if score > self.score {
                self.best = self.candidate;
                self.score = score;
            }
            self.candidate += 1;
        }
    }
}

/// Overlap windows, sign-search scratch and the trigger-period position sweep.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Stretch {
    windows: [Window; 2],
    search: Search,
    width: i32,
    pitch: f32,
    next_ratio: f32,
    env: f32,
    env_step: f32,
    elapsed: u32,
    clock: f32,
    triggered: u32,
}

impl Stretch {
    fn schedule(&mut self, slot: usize, frames: i32, head: u32, p: &StretchSettings) {
        let source = self.search.best_position();
        let width = p.frames(self.width);
        self.windows[slot] = Window {
            start: source - width / 2,
            step: (65536. * self.next_ratio) as u32,
            envelope_step: 2. / width as f32,
            ..Window::zeroed()
        };
        self.pitch += (p.pitch - self.pitch).clamp(-12., 12.);
        self.next_ratio = semitones_to_ratio(self.pitch);
        let error = p.width - self.width;
        if error.abs() > 64 {
            self.width = (self.width + (error >> 5)) & !3;
        }
        let width = p.frames(self.width);
        let limit =
            (frames - (2. * width as f32 * semitones_to_ratio(-self.pitch)) as i32 - 2 * width)
                .max(0);
        let position = p.position + (1. - self.env) * (1. - p.position);
        let target = head as i32 - (limit as f32 * position) as i32 - width;
        let stride = (self.width as f32 / 2048.).clamp(1., 2.) * p.scale;
        self.search.begin(
            source,
            target,
            width,
            (65536. * stride * self.next_ratio.max(1.25)) as u32,
        );
    }

    pub(crate) fn tick(
        &mut self,
        tape: &[[f32; 2]],
        head: u32,
        recorded: u32,
        p: &StretchSettings,
        trigger: bool,
    ) -> [f32; 2] {
        let first = self.width == 0;
        if first {
            self.width = 2048;
            self.next_ratio = 1.;
            self.env_step = 0.5;
        }
        self.triggered |= u32::from(trigger);
        if self.clock <= 0. {
            self.elapsed = self.elapsed.saturating_add(1);
            if self.triggered != 0 {
                self.env = 0.;
                self.env_step = (1. / self.elapsed as f32).clamp(0.0001, 0.1);
                self.elapsed = 0;
                self.triggered = 0;
            }
            self.env = (self.env + self.env_step).min(1.);
            self.clock += p.rate;
        }
        self.clock -= 1000.;
        if first {
            self.schedule(0, tape.len() as i32, head, p);
        }
        self.search.advance(tape, recorded);
        let mut out = [0.; 2];
        let mut next = None;
        for (i, window) in self.windows.iter_mut().enumerate() {
            if window.add(tape, recorded, &mut out) {
                next = Some(1 - i);
            }
        }
        if let Some(i) = next {
            self.schedule(i, tape.len() as i32, head, p);
            self.windows[i].add(tape, recorded, &mut out);
        }
        out
    }
}
