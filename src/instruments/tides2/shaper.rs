//! Original ramp warping, discontinuity correction and shape interpolation.
use super::generator::Function;
use crate::dsp::table;
use bytemuck::{Pod, Zeroable};

const SHAPES: &[u8; 12300 * 2] = include_bytes!("tables/shapes.i16le");
const BIPOLAR: &[u8; 1028 * 4] = include_bytes!("tables/bipolar.f32le");
const UNIPOLAR: &[u8; 1028 * 4] = include_bytes!("tables/unipolar.f32le");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Shaper {
    next: f32,
    previous_shift: f32,
    previous_input: f32,
    previous_output: f32,
    breakpoint: f32,
}

fn integrated(t: f32) -> f32 {
    let a = 0.5 * t;
    let b = a * a;
    0.1875 - a + 1.5 * b - b * b
}

impl Shaper {
    fn band_limited(&mut self, phase: f32, frequency: f32, width: f32, pulse: bool) -> f32 {
        let wrap = if phase < width * 0.5 {
            0.
        } else if phase > 0.5 + width * 0.5 {
            1.
        } else {
            width
        };
        let up = width.recip();
        let down = (1. - width).recip();
        let mut current = self.next;
        let mut next = 0.;
        let d = phase - wrap;
        if d >= 0. && d < frequency {
            let t = d / frequency;
            let sign = if wrap == width { 1. } else { -1. };
            if pulse {
                current += 0.5 * t * t * sign;
                next -= 0.5 * (1. - t) * (1. - t) * sign;
            } else {
                let step = -(up + down) * frequency * sign;
                current += integrated(1. - t) * step;
                next += integrated(t) * step;
            }
        }
        let raw = if pulse {
            f32::from(phase >= width)
        } else if phase < width {
            phase * up
        } else {
            1. - (phase - width) * down
        };
        self.next = next + raw;
        current
    }
    pub(super) fn pulse(&mut self, phase: f32, f: f32, width: f32) -> f32 {
        let width = width.max(f * 2.).min(1. - 2. * f);
        self.band_limited(phase, f, width, true)
    }
    pub(super) fn slope(
        &mut self,
        function: Function,
        audio: bool,
        mut phase: f32,
        shift: f32,
        mut f: f32,
        width: f32,
    ) -> f32 {
        if function == Function::Ar {
            return phase;
        }
        if function == Function::Loop && shift != 0. {
            phase += shift;
            f += shift - self.previous_shift;
            self.previous_shift = shift;
            if phase >= 1. {
                phase -= 1.;
            } else if phase < 0. {
                phase += 1.;
            }
        }
        let width = width.max(f.abs() * 2.).min(1. - 2. * f.abs());
        if function == Function::Loop && audio {
            self.band_limited(phase, f, width, false)
        } else if phase < width {
            phase * (0.5 / width)
        } else {
            (phase - width) * (0.5 / (1. - width)) + 0.5
        }
    }
    pub(super) fn shape(&mut self, input: f32, shape: f32, ar: bool) -> f32 {
        let row = (shape as usize).min(10);
        let index = 1024. * input;
        let offset = (index as i32 & 1023) as usize;
        let at =
            |i: usize| f32::from(i16::from_le_bytes([SHAPES[i * 2], SHAPES[i * 2 + 1]])) / 32768.;
        let sample = |i: usize| {
            let j = i * 1025 + offset;
            let a = at(j);
            a + (at(j + 1) - a) * index.fract()
        };
        let x = sample(row);
        let mut value = x + (sample(row + 1) - x) * shape.fract();
        if ar {
            if self.previous_input <= 0.5 && input > 0.5 || self.previous_input > 0.5 && input < 0.5
            {
                self.breakpoint = self.previous_output;
            } else if input == 1. {
                self.breakpoint = 1.;
            } else if input == 0.5 {
                self.breakpoint = 0.;
            }
            value = if input <= 0.5 {
                self.breakpoint + (1. - self.breakpoint) * value
            } else {
                self.breakpoint * value
            };
            self.previous_input = input;
            self.previous_output = value;
        }
        value
    }
}

pub(super) fn fold(x: f32, amount: f32, looping: bool) -> f32 {
    let (input, index, lut, gain) = if looping {
        let x = 2. * x - 1.;
        (x, 0.5 + x * (0.03 + 0.46 * amount), BIPOLAR, 5.)
    } else {
        (x, x * amount, UNIPOLAR, 8.)
    };
    let folded = if amount > 0. {
        table(lut, (index * 1024.).clamp(0., 1026.))
    } else {
        0.
    };
    gain * (input + (folded - input) * amount)
}
