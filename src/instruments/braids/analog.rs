//! Band-limited oscillator kernels from Braids, clocked at 96 kHz.

use super::digital::{increment, sine};
use bytemuck::{Pod, Zeroable};

pub(super) const SAW: u32 = 0;
pub(super) const VARIABLE_SAW: u32 = 1;
pub(super) const CSAW: u32 = 2;
pub(super) const SQUARE: u32 = 3;
pub(super) const TRIANGLE: u32 = 4;
pub(super) const SINE: u32 = 5;
pub(super) const TRIANGLE_FOLD: u32 = 6;
pub(super) const SINE_FOLD: u32 = 7;
pub(super) const BUZZ: u32 = 8;
const COMBS: &[u8] = include_bytes!("tables/combs.i16le");
const SINE_FOLDER: &[u8] = include_bytes!("tables/sine-fold.i16le");
const TRI_FOLDER: &[u8] = include_bytes!("tables/triangle-fold.i16le");

fn word(table: &[u8], index: usize) -> i32 {
    i32::from(i16::from_le_bytes([table[index * 2], table[index * 2 + 1]]))
}

pub(super) fn shape_sample(table: &[u8], index: i32) -> i32 {
    let a = word(table, (index >> 8) as usize);
    let b = word(table, (index >> 8) as usize + 1);
    a + (((b - a) * (index & 255)) >> 8)
}

fn comb(zone: usize, phase: u32) -> i32 {
    let index = zone * 257 + (phase >> 24) as usize;
    let a = word(COMBS, index);
    a + ((word(COMBS, index + 1) - a).wrapping_mul(((phase >> 8) & 65535) as i32) >> 16)
}

fn triangle(phase: u32) -> i32 {
    let phase = phase >> 16;
    let wave = (phase << 1) ^ if phase & 32768 != 0 { 65535 } else { 0 };
    i32::from((wave + 32768) as i16)
}

pub(super) fn interpolated(start: i32, end: i32, frame: u32) -> i32 {
    start + (((end - start) * (frame as i32 + 1) * (32767 / 24)) >> 15)
}

// A discontinuity spans the current sample and the next. Keeping both terms
// also preserves the fractional reset time passed from a sync master.
pub(super) fn blep(t: u32) -> (i32, i32) {
    let t = t.min(65535);
    let other = 65535 - t;
    (((t * t) >> 18) as i32, -(((other * other) >> 18) as i32))
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Oscillator {
    phase: u32,
    increment: u32,
    step: u32,
    target: u32,
    shape: u32,
    high: u32,
    next: i32,
    depth: i32,
    pitch: i32,
    start: i32,
    parameter: i32,
    aux: i32,
}

impl Oscillator {
    pub(super) fn update(&mut self, shape: u32, mut pitch: i32, mut parameter: i32, mut aux: i32) {
        if self.shape != shape {
            self.phase = 0;
            self.high = 0;
            self.next = 0;
            self.depth = -16383;
            self.parameter = 0;
            pitch = 60 * 128;
            parameter = 0;
            aux = 0;
        }
        self.shape = shape;
        self.target = increment(i32::from(pitch as i16), 96000.);
        self.step = if self.increment < self.target {
            (self.target - self.increment) / 24
        } else {
            !((self.increment - self.target) / 24)
        };
        self.pitch = pitch.clamp(0, 16384);
        self.start = self.parameter;
        self.parameter = parameter;
        self.aux = aux;
    }

    /// Returns one signed sample and the master's fractional wrap time (0 if no wrap).
    pub(super) fn tick(&mut self, sync: u8, frame: u32) -> (i32, u8) {
        if self.shape == BUZZ {
            self.phase = if sync != 0 {
                0
            } else {
                self.phase.wrapping_add(self.target)
            };
            let shifted = self.pitch + ((32767 - self.parameter) >> 1);
            let zone = ((shifted >> 10) as usize).min(14);
            let a = comb(zone, self.phase);
            let b = comb((zone + 1).min(14), self.phase);
            let balance = (shifted << 6) as u16;
            return (
                i32::from((a + ((b - a).wrapping_mul(i32::from(balance)) >> 16)) as i16),
                0,
            );
        }
        self.increment = self.increment.wrapping_add(self.step);
        if self.shape <= SQUARE {
            return self.edge_sample(sync);
        }
        if self.shape == SINE {
            self.phase = if sync != 0 {
                0
            } else {
                self.phase.wrapping_add(self.increment)
            };
            return (sine(self.phase), 0);
        }
        if sync != 0 {
            self.phase = 0;
        }
        let gain = 2048 + ((interpolated(self.start, self.parameter, frame) * 30720) >> 15);
        let mut sample = 0;
        for _ in 0..2 {
            self.phase = self.phase.wrapping_add(self.increment >> 1);
            let value = match self.shape {
                TRIANGLE => triangle(self.phase),
                SINE_FOLD => shape_sample(SINE_FOLDER, ((sine(self.phase) * gain) >> 15) + 32768),
                _ => shape_sample(TRI_FOLDER, ((triangle(self.phase) * gain) >> 15) + 32768),
            };
            sample += value >> 1;
        }
        (sample, 0)
    }

    fn edge_sample(&mut self, sync: u8) -> (i32, u8) {
        let inc = self.increment;
        let unit = inc >> 16;
        let width = match self.shape {
            CSAW => (self.parameter as u32 * 49152).max(inc.wrapping_mul(8)),
            VARIABLE_SAW => (self.parameter.max(1024) as u32) << 16,
            SQUARE => ((32768 - self.parameter.min(32000)) as u32) << 16,
            _ => 0,
        };
        let reset_time = u32::from(sync.saturating_sub(1)) << 9;
        let mut process_edges = sync == 0;
        let mut current = self.next;
        self.next = 0;
        if sync != 0 {
            let before = self
                .phase
                .wrapping_add((65535 - reset_time).wrapping_mul(unit));
            process_edges =
                before < self.phase || (self.shape != SAW && self.high == 0 && before >= width);
            let (first, next) = blep(reset_time);
            match self.shape {
                SQUARE if before >= width => {
                    current -= first;
                    self.next -= next;
                }
                CSAW if self.phase >= width => {
                    self.depth = -2048 + (self.aux >> 2);
                    let delta = self.depth - (before >> 18) as i32;
                    current += (delta * first) >> 15;
                    self.next += (delta * next) >> 15;
                }
                VARIABLE_SAW => {
                    let delta = (width.wrapping_neg() >> 18) as i32
                        - (before >> 18) as i32
                        - (before.wrapping_sub(width) >> 18) as i32;
                    current += (delta * first) >> 15;
                    self.next += (delta * next) >> 15;
                }
                SAW => {
                    let depth = (before >> 17) as i32;
                    current -= (depth * first) >> 15;
                    self.next -= (depth * next) >> 15;
                }
                _ => {}
            }
        }
        self.phase = self.phase.wrapping_add(inc);
        let mut wrapped = self.phase < inc;
        let master_sync = if wrapped {
            (self.phase / (inc >> 7).max(1) + 1) as u8
        } else {
            0
        };
        if process_edges {
            if self.shape == SAW {
                if wrapped {
                    let (first, next) = blep(self.phase / unit.max(1));
                    current -= first;
                    self.next -= next;
                }
            } else {
                loop {
                    if self.high == 0 {
                        if self.phase < width {
                            break;
                        }
                        let (first, next) = blep((self.phase - width) / unit.max(1));
                        match self.shape {
                            SQUARE => {
                                current += first;
                                self.next += next;
                            }
                            VARIABLE_SAW => {
                                current -= first >> 1;
                                self.next -= next >> 1;
                            }
                            _ => {
                                let delta = (self.phase >> 18) as i32 - self.depth;
                                current += (delta * first) >> 15;
                                self.next += (delta * next) >> 15;
                            }
                        }
                        self.high = 1;
                    }
                    if !wrapped {
                        break;
                    }
                    let (first, next) = blep(self.phase / unit.max(1));
                    match self.shape {
                        SQUARE => {
                            current -= first;
                            self.next -= next;
                        }
                        VARIABLE_SAW => {
                            current -= first >> 1;
                            self.next -= next >> 1;
                        }
                        _ => {
                            self.depth = -2048 + (self.aux >> 2);
                            let delta = self.depth - 16383;
                            current += (delta * first) >> 15;
                            self.next += (delta * next) >> 15;
                        }
                    }
                    self.high = 0;
                    wrapped = false;
                }
            }
        }
        if sync != 0 {
            self.phase = reset_time.wrapping_mul(unit);
            self.high = 0;
        }
        self.next += match self.shape {
            SQUARE => {
                if self.phase < width {
                    0
                } else {
                    32767
                }
            }
            CSAW => {
                if self.phase < width {
                    self.depth
                } else {
                    (self.phase >> 18) as i32
                }
            }
            VARIABLE_SAW => ((self.phase >> 18) + (self.phase.wrapping_sub(width) >> 18)) as i32,
            _ => (self.phase >> 17) as i32,
        };
        let midpoint = if self.shape == CSAW { 8192 } else { 16384 };
        (i32::from(((current - midpoint) << 1) as i16), master_sync)
    }
}
