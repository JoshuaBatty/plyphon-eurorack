//! Timbre and Color routing for Braids' thirteen virtual analog models.

use super::analog::{
    interpolated, shape_sample, Oscillator, BUZZ, CSAW, SAW, SINE, SINE_FOLD, SQUARE, TRIANGLE,
    TRIANGLE_FOLD, VARIABLE_SAW,
};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 12;
const FUZZ: &[u8] = include_bytes!("tables/fuzz.i16le");
const CUTOFF: &[u8] = include_bytes!("tables/cutoff.u16le");
const INTERVALS: [i32; 65] = [
    -24 * 128,
    -24 * 128,
    -24 * 128 + 4,
    -23 * 128,
    -22 * 128,
    -21 * 128,
    -20 * 128,
    -19 * 128,
    -18 * 128,
    -17 * 128 - 4,
    -17 * 128,
    -16 * 128,
    -15 * 128,
    -14 * 128,
    -13 * 128,
    -12 * 128 - 4,
    -12 * 128,
    -11 * 128,
    -10 * 128,
    -9 * 128,
    -8 * 128,
    -7 * 128 - 4,
    -7 * 128,
    -6 * 128,
    -5 * 128,
    -4 * 128,
    -3 * 128,
    -2 * 128,
    -128,
    -24,
    -8,
    -4,
    0,
    4,
    8,
    24,
    128,
    2 * 128,
    3 * 128,
    4 * 128,
    5 * 128,
    6 * 128,
    7 * 128,
    7 * 128 + 4,
    8 * 128,
    9 * 128,
    10 * 128,
    11 * 128,
    12 * 128,
    12 * 128 + 4,
    13 * 128,
    14 * 128,
    15 * 128,
    16 * 128,
    17 * 128,
    17 * 128 + 4,
    18 * 128,
    19 * 128,
    20 * 128,
    21 * 128,
    22 * 128,
    23 * 128,
    24 * 128 - 4,
    24 * 128,
    24 * 128,
];

fn detune(knob: i32) -> i32 {
    let a = INTERVALS[(knob >> 9) as usize];
    let b = INTERVALS[(((knob >> 8) + 1) >> 1) as usize];
    a + (((b - a) * i32::from((knob << 8) as u16)) >> 16)
}

fn mix(a: i32, b: i32, balance: i32) -> i32 {
    (a * (65535 - balance) + b * balance) >> 16
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Voice {
    oscillators: [Oscillator; 3],
    previous_color: i32,
    color: i32,
    balance: i32,
    cutoff: i32,
    drive: i32,
    low_pass: i32,
}

impl Voice {
    pub(super) fn update(&mut self, model: u32, pitch: i32, timbre: i32, color: i32) {
        self.previous_color = self.color;
        self.color = color;
        let [a, b, c] = &mut self.oscillators;
        match model - FIRST {
            0 => a.update(CSAW, pitch, timbre, color),
            1 => {
                let (shape, param, second, balance) = if timbre <= 10922 {
                    (TRIANGLE, 0, SAW, timbre * 6)
                } else if timbre <= 21845 {
                    (SQUARE, 0, SAW, 65535 - (timbre - 10923) * 6)
                } else {
                    (SQUARE, (timbre - 21846) * 3, SINE, 0)
                };
                a.update(shape, pitch, param, 0);
                b.update(second, pitch, 0, 0);
                self.balance = balance;
                let phase = ((pitch - (color >> 1) + 16384).clamp(0, 32767) as u32) << 17;
                let at = |offset: usize| {
                    i32::from(u16::from_le_bytes([
                        CUTOFF[2 * offset],
                        CUTOFF[2 * offset + 1],
                    ]))
                };
                let index = (phase >> 24) as usize;
                self.cutoff = at(index)
                    + (((at(index + 1) - at(index)) * ((phase >> 8) & 65535) as i32) >> 16);
                self.drive = (color * 2 - (pitch - 80 * 128).max(0) * 16).max(0);
            }
            2 => {
                a.update(VARIABLE_SAW, pitch, timbre, 0);
                b.update(SQUARE, pitch, timbre, 0);
            }
            3 => {
                let attenuate = |threshold: i32, slope: i32| {
                    (32767i32 - (pitch - threshold * 128) * slope).clamp(0, 32767)
                };
                a.update(SINE_FOLD, pitch, (timbre * attenuate(92, 6)) >> 15, 0);
                b.update(TRIANGLE_FOLD, pitch, (timbre * attenuate(80, 7)) >> 15, 0);
            }
            4 => {
                a.update(BUZZ, pitch, timbre, 0);
                b.update(BUZZ, pitch + (color >> 8), timbre, 0);
            }
            5 | 6 => {
                a.update(
                    if model - FIRST == 5 {
                        SQUARE
                    } else {
                        VARIABLE_SAW
                    },
                    pitch,
                    timbre,
                    0,
                );
                b.update(
                    SQUARE,
                    pitch - if color < 16384 { 24 * 128 } else { 12 * 128 },
                    0,
                    0,
                );
            }
            7 | 8 => {
                let shape = if model - FIRST == 7 { SQUARE } else { SAW };
                a.update(shape, pitch, 0, 0);
                b.update(shape, pitch + (timbre >> 2), 0, 0);
            }
            shape => {
                let wave = [SAW, SQUARE, TRIANGLE, SINE][(shape - 9) as usize];
                a.update(wave, pitch, 0, 0);
                b.update(wave, pitch + detune(timbre), 0, 0);
                c.update(wave, pitch + detune(color), 0, 0);
            }
        }
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, sync: u8) -> i32 {
        let shape = model - FIRST;
        let (a, master_sync) = self.oscillators[0].tick(sync, frame);
        if shape == 0 {
            let shifted = a + ((32767 - self.color) >> 4);
            return i32::from(((shifted * 13) >> 3) as i16);
        }
        let sync_b = if matches!(shape, 7 | 8) {
            master_sync
        } else {
            sync
        };
        let (b, _) = self.oscillators[1].tick(sync_b, frame);
        let color = interpolated(self.previous_color, self.color, frame);
        let value = match shape {
            1 => {
                let sound = mix(a, b, self.balance);
                self.low_pass = (self.low_pass
                    + ((sound - self.low_pass).wrapping_mul(self.cutoff) >> 15))
                    .clamp(-32767, 32767);
                mix(sound, shape_sample(FUZZ, self.low_pass + 32768), self.drive)
            }
            2 => mix(a, (b * 148) >> 8, color << 1),
            3 => mix(a, b, color << 1),
            4 => (a >> 1) + (b >> 1),
            5 | 6 => mix(
                a,
                b,
                if color < 16384 {
                    16383 - color
                } else {
                    color - 16384
                } << 1,
            ),
            7 | 8 => (mix(a, b, color << 1) >> 2) * 3,
            _ => {
                let (c, _) = self.oscillators[2].tick(sync, frame);
                ((a * 21) >> 6) + ((b * 21) >> 6) + ((c * 21) >> 6)
            }
        };
        i32::from(value as i16)
    }
}
