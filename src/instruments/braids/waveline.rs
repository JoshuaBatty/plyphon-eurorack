//! Wavetable line scanning and four-voice paraphonic chords.

use super::digital::increment;
use super::WAVES;
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 30;
const LINE: [u8; 64] = [
    187, 179, 154, 155, 135, 134, 137, 19, 24, 3, 8, 66, 79, 25, 180, 174, 64, 127, 198, 15, 10, 7,
    11, 0, 191, 192, 115, 238, 237, 236, 241, 47, 70, 76, 235, 26, 133, 208, 34, 175, 183, 146,
    147, 148, 150, 151, 152, 153, 117, 138, 32, 33, 35, 125, 199, 201, 30, 31, 193, 27, 29, 21, 18,
    182,
];
const CHORD_WAVES: [u8; 33] = [
    157, 161, 171, 188, 189, 191, 192, 193, 196, 198, 201, 234, 232, 229, 226, 224, 1, 2, 3, 4, 5,
    8, 12, 32, 36, 42, 47, 252, 254, 141, 139, 135, 174,
];
const CHORDS: [[i32; 3]; 17] = [
    [2, 4, 6],
    [16, 32, 48],
    [2 * 128, 7 * 128, 12 * 128],
    [3 * 128, 7 * 128, 10 * 128],
    [3 * 128, 7 * 128, 12 * 128],
    [3 * 128, 7 * 128, 14 * 128],
    [3 * 128, 7 * 128, 17 * 128],
    [7 * 128, 12 * 128, 19 * 128],
    [7 * 128, 3 + 12 * 128, 5 + 19 * 128],
    [4 * 128, 7 * 128, 17 * 128],
    [4 * 128, 7 * 128, 14 * 128],
    [4 * 128, 7 * 128, 12 * 128],
    [4 * 128, 7 * 128, 11 * 128],
    [5 * 128, 7 * 128, 12 * 128],
    [4, 7 * 128, 12 * 128],
    [4, 4 + 12 * 128, 12 * 128],
    [4, 4 + 12 * 128, 12 * 128],
];

fn wave(id: u8, phase: u32) -> i32 {
    let index = usize::from(id) * 129 + (phase >> 24) as usize;
    let a = i32::from(WAVES[index]);
    let b = i32::from(WAVES[index + 1]);
    i32::from(
        ((a << 8) + ((b - a).wrapping_mul((phase & 0x00ff_ffff) as i32) >> 16) - 32768) as i16,
    )
}

pub(super) fn crossfade(a: u8, b: u8, phase: u32, mix: i32) -> i32 {
    let a = wave(a, phase);
    let b = wave(b, phase);
    i32::from((a + ((b - a).wrapping_mul(mix) >> 16)) as i16)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct WaveLine {
    phases: [u32; 4],
    steps: [u32; 4],
    waves: [u8; 4],
    scan: i32,
    balance: i32,
    color: i32,
    seed: u32,
}

impl WaveLine {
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
        self.color = color;
        self.steps[0] = carrier;
        if model == FIRST {
            self.waves[0] = LINE[(self.scan >> 10) as usize];
            self.scan = (3 * self.scan + 2 * timbre) >> 2;
            let index = (self.scan >> 10) as usize;
            self.waves[1] = LINE[index];
            // The original line has 64 entries. Hold its last wave at the end of the scan.
            self.waves[2] = LINE[(index + 1).min(LINE.len() - 1)];
            self.balance = i32::from((self.scan << 6) as u16);
        } else {
            if strike {
                for phase in &mut self.phases {
                    crate::dsp::bipolar_noise(&mut self.seed);
                    *phase = self.seed;
                }
            }
            let chord = (color >> 11) as usize;
            let blend = ((i32::from((color << 5) as u16) - 30720) * 16).clamp(0, 65535);
            for (step, (a, b)) in self.steps[1..]
                .iter_mut()
                .zip(CHORDS[chord].into_iter().zip(CHORDS[chord + 1]))
            {
                let offset = a + (((b - a) * blend) >> 16);
                *step = increment(pitch + offset, 96000.);
            }
            let index = (timbre >> 10) as usize;
            self.waves[0] = CHORD_WAVES[index];
            self.waves[1] = CHORD_WAVES[index + 1];
            self.balance = i32::from((timbre << 6) as u16);
        }
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, sync: bool) -> i32 {
        if model != FIRST {
            let mut sum = 0;
            for (phase, step) in self.phases.iter_mut().zip(self.steps) {
                *phase = phase.wrapping_add(step);
                sum += crossfade(self.waves[0], self.waves[1], *phase >> 1, self.balance);
            }
            return sum >> 2;
        }
        if sync {
            self.phases[0] = 0;
        }
        let [last, current, next, _] = self.waves;
        let mix = i32::from((self.color << 3) as u16);
        let mut sum = 0;
        for tap in 0..2 {
            let phase = self.phases[0] >> 1;
            let rough = ((frame * 2 + tap) * (32768 / 24)) as i32;
            let (a, b) = match self.color >> 13 {
                0 => (
                    crossfade(last, current, phase & 0xfe000000, rough),
                    crossfade(last, current, phase, rough),
                ),
                1 => (
                    crossfade(last, current, phase, rough),
                    crossfade(current, next, phase, self.balance),
                ),
                2 => (
                    crossfade(current, next, phase, self.balance),
                    crossfade(current, next, phase & 0xfe000000, self.balance),
                ),
                _ => (
                    crossfade(current, next, phase & 0xfe000000, self.balance),
                    crossfade(current, next, phase & 0xf8000000, self.balance),
                ),
            };
            sum += (a * (65535 - mix) + b * mix) >> 16;
            self.phases[0] = self.phases[0].wrapping_add(self.steps[0] >> 1);
        }
        sum >> 1
    }
}
