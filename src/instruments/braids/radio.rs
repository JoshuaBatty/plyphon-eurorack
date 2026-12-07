//! Quadrature digital modulation and the hidden Morse-code oscillator.

use super::digital::{increment, sine, word, SINE};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 37;
const CODE: &[u8] = include_bytes!("tables/morse.u8");
const I: [i32; 4] = [23100, 23100, -23100, -23100];
const Q: [i32; 4] = [23100, -23100, -23100, 23100];

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Radio {
    phase: u32,
    step: u32,
    symbol_phase: u32,
    symbol_step: u32,
    symbol_count: u32,
    data: u32,
    filter: i32,
    elapsed: u32,
    duration: u32,
    code_position: u32,
    remaining: i32,
    keyed: u32,
    drift: i32,
    seed: u32,
    color: i32,
    noise_floor: i32,
}

impl Radio {
    pub(super) fn start(&mut self) {
        self.seed = 33;
    }
    pub(super) fn update(
        &mut self,
        model: u32,
        pitch: i32,
        carrier: u32,
        timbre: i32,
        color: i32,
        strike: bool,
    ) {
        self.step = carrier;
        self.color = color;
        if model == FIRST {
            self.symbol_step = increment(pitch - 1536 + ((timbre - 32767) >> 3), 96000.);
            if strike {
                self.symbol_count = 0;
            }
        } else {
            self.duration = 3600 + ((32767 - timbre) as u32 >> 2);
            self.noise_floor = 1024 + (color >> 3);
            if strike {
                self.keyed = 0;
                self.elapsed = 0;
                self.remaining = 10;
                self.code_position = u32::MAX;
                self.drift = 32767;
            }
        }
    }

    pub(super) fn tick(&mut self, model: u32) -> i32 {
        self.phase = self.phase.wrapping_add(self.step);
        if model == FIRST {
            self.symbol_phase = self.symbol_phase.wrapping_add(self.symbol_step);
            if self.symbol_phase < self.symbol_step {
                self.symbol_count += 1;
                if self.symbol_count & 3 != 0 {
                    self.data >>= 2;
                } else {
                    self.symbol_count %= 64 + 4 * 256;
                    self.data = match self.symbol_count {
                        0..32 => 0,
                        32..48 => 0x99,
                        48..64 => 0xcc,
                        _ => {
                            self.filter = (self.filter * 3 + self.color) >> 2;
                            (self.filter >> 7) as u8 as u32
                        }
                    };
                }
            }
            let symbol = (self.data & 3) as usize;
            let i = sine(self.phase);
            let q = sine(self.phase.wrapping_add(1 << 30));
            return i32::from((((Q[symbol] * q) >> 15) + ((I[symbol] * i) >> 15)) as i16);
        }
        let tone = if self.keyed != 0 {
            (sine(self.phase) * 3) >> 2
        } else {
            0
        };
        self.elapsed += 1;
        if self.elapsed > self.duration {
            self.elapsed = 0;
            self.remaining -= 1;
            if self.remaining == 0 {
                self.code_position = self.code_position.wrapping_add(1);
                self.keyed ^= 1;
                let byte = CODE[(self.code_position >> 2) as usize];
                let symbol = (byte >> ((self.code_position & 3) * 2)) & 3;
                self.remaining = (2 << symbol) - 1;
                if self.remaining == 15 {
                    self.remaining = 100;
                    self.keyed = 0;
                    self.code_position = u32::MAX;
                }
                self.phase = 1 << 30;
            }
        }
        crate::dsp::bipolar_noise(&mut self.seed);
        self.drift = self
            .drift
            .wrapping_add(i32::from((self.seed >> 16) as i16) >> 2);
        let intensity = (self.drift >> 8).abs().clamp(self.noise_floor, 16000);
        crate::dsp::bipolar_noise(&mut self.seed);
        let noise = (i32::from((self.seed >> 16) as i16) * intensity) >> 15;
        let noise = (noise * word(SINE, ((self.phase >> 22) & 255) as usize)) >> 15;
        let sample = (tone + noise).clamp(-32767, 32767);
        let square = (sample * sample) >> 14;
        (sample + (square.wrapping_mul(self.color) >> 15)).clamp(-32767, 32767)
    }
}
