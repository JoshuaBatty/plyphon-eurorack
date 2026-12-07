//! Number Station's tone and spoken-digit radio signals, in four-sample groups.

use super::{
    interpolate,
    modulation::{rate_increment, FOLD},
    pulses::random,
    tables::SINE,
    BandPass, CUTOFF, DAMP,
};
use crate::dsp::wave_1024;
use bytemuck::{Pod, Zeroable};

const DIGITS: &[u8; 36824] = include_bytes!("tables/digits.u8");
const START: [usize; 11] = [
    0, 4913, 7830, 11306, 14601, 18651, 22308, 26438, 30495, 33296, 36801,
];

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Radio {
    gate: [u8; 4],
    samples: [i16; 4],
    filter: [BandPass; 2],
    cursor: u32,
    digit: u32,
    drift: i32,
    phase: u32,
    noise_phase: u32,
    ring_phase: u32,
    interference: u32,
    amplitude: i32,
    noise: i32,
    previous_inner: i32,
    previous_outer: i32,
}

impl Radio {
    pub(super) fn tick(
        &mut self,
        flags: u32,
        knobs: [u32; 4],
        seed: &mut u32,
        speech: bool,
    ) -> i32 {
        let i = self.cursor as usize;
        self.gate[i] = flags as u8;
        self.cursor = (self.cursor + 1) % 4;
        if self.cursor == 0 {
            self.fill(knobs, seed, speech);
        }
        i32::from(self.samples[self.cursor as usize])
    }

    fn fill(&mut self, p: [u32; 4], seed: &mut u32, speech: bool) {
        let pitch = p[0];
        let increment = if speech {
            if pitch < 32768 {
                24576 + (pitch >> 2)
            } else {
                16384 + (pitch >> 1)
            }
        } else {
            (rate_increment((pitch >> 2) + 40960) << 6).wrapping_mul(self.digit + 1)
        };
        let target = i32::from(random(seed) as i16);
        self.drift += if target > self.drift {
            (target - self.drift) >> 13
        } else {
            -((self.drift - target) >> 13)
        };
        for g in self.gate {
            if g & 2 != 0 {
                let draw = u32::from(random(seed));
                if draw < p[1] {
                    let change = u32::from((draw >> 2) as u8);
                    self.digit = if speech { change % 10 } else { change & 3 };
                }
                if speech {
                    self.phase = (START[self.digit as usize] as u32) << 16;
                }
            }
            if g & 1 != 0 {
                self.amplitude += (32767 - self.amplitude) >> 6;
            } else {
                self.amplitude -= self.amplitude >> 6;
                if (1..64).contains(&self.amplitude) {
                    self.amplitude -= 1;
                }
            }
        }

        let mut digit = if speech {
            let index = (self.phase >> 16) as usize;
            if index < START[self.digit as usize + 1] {
                let read = |n: usize| i32::from(DIGITS[n] ^ (n as u8).wrapping_mul(53));
                let a = read(index);
                let v =
                    (a << 8) + (((read(index + 1) - a) * (self.phase & 65535) as i32) >> 8) - 32768;
                self.phase = self.phase.wrapping_add(increment);
                v
            } else {
                0
            }
        } else {
            self.phase = self
                .phase
                .wrapping_add(increment)
                .wrapping_add((self.noise << 10) as u32);
            (wave_1024(SINE, self.phase) * self.amplitude) >> 16
        };
        let drive = 8192 + (((32767 - 8192) * p[3]) >> 16) as i32;
        let level = 256 + (p[2] >> 3) as i32;
        digit += ((digit - ((digit + 4096) ^ 0x055a)) * drive) >> 15;
        let raw = i32::from(random(seed) as i16);
        self.noise += (raw - self.noise) >> 6;
        self.noise_phase = self.noise_phase.wrapping_add(238370685);
        let mut noise = (self.noise * wave_1024(SINE, self.noise_phase)) >> 12;
        self.interference = self.interference.wrapping_add(710101260);
        let i = (self.interference >> 22) as usize * 2;
        noise += (drive * i32::from(i16::from_le_bytes([SINE[i], SINE[i + 1]]))) >> 18;
        let mut inner = digit + (((noise - digit) * level) >> 15);
        if raw >= 32767 - (level >> 7) {
            inner = 0;
        }
        let offset = 38654706i32.wrapping_mul(self.drift) >> 10;
        self.ring_phase = self
            .ring_phase
            .wrapping_add(38654706u32.wrapping_add(offset as u32));
        let ring = ((wave_1024(SINE, self.ring_phase) >> 1) * inner) >> 15;
        inner = (inner + ((ring * drive) >> 15)).clamp(-32767, 32767);
        inner = wave_1024(
            FOLD,
            (inner as u32).wrapping_mul(8192).wrapping_add(1 << 31),
        );

        for (i, sample) in [((inner + self.previous_inner) >> 1), inner]
            .into_iter()
            .enumerate()
        {
            let hp = self.filter[0]
                .outputs(
                    sample,
                    interpolate(CUTOFF, 70 << 7),
                    interpolate(DAMP, 8000),
                    -32767,
                )
                .1;
            self.filter[1].step(
                hp,
                interpolate(CUTOFF, 120 << 7),
                interpolate(DAMP, 16000),
                -32767,
            );
            let outer = self.filter[1].low;
            self.samples[2 * i] = ((self.previous_outer + outer) >> 1) as i16;
            self.samples[2 * i + 1] = outer as i16;
            self.previous_outer = outer;
        }
        self.previous_inner = inner;
    }
}
