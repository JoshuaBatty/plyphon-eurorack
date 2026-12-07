//! Additive struck bell and drum. The partials advance once per pair of 96 kHz samples.
use super::digital::{increment, sine, unsigned_wave};
use bytemuck::{Pod, Zeroable};

pub(super) const BELL: u32 = 39;

const BELL_PITCH: [i32; 11] = [
    -1284, -1283, -184, -183, 385, 1175, 1536, 2233, 2434, 2934, 3110,
];
const BELL_GAIN: [i32; 11] = [
    8192, 5488, 8192, 14745, 21872, 13680, 11960, 10895, 10895, 6144, 10895,
];
const BELL_LONG: [i32; 11] = [
    65533, 65533, 65533, 65532, 65531, 65531, 65530, 65529, 65527, 65523, 65519,
];
const BELL_SHORT: [i32; 11] = [
    65308, 65283, 65186, 65123, 64839, 64889, 64632, 64409, 64038, 63302, 62575,
];
const DRUM_PITCH: [i32; 6] = [0, 0, 1041, 1747, 1846, 3072];
const DRUM_GAIN: [i32; 6] = [16986, 2654, 3981, 5308, 3981, 2985];
const DRUM_LONG: [i32; 6] = [65533, 65531, 65531, 65531, 65531, 65516];
const DRUM_SHORT: [i32; 6] = [65083, 64715, 64715, 64715, 64715, 62312];

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Struck {
    phases: [u32; 11],
    increments: [u32; 11],
    gains: [i32; 11],
    targets: [i32; 6],
    next_partial: u32,
    previous: i32,
    noise_lp: [i32; 3],
    cutoff: i32,
    harmonic_gain: i32,
    noise_gain: i32,
}

fn decay(gain: i32, balance: i32, slow: i32, fast: i32) -> i32 {
    let coefficient = slow - (((slow - fast) * balance) >> 7);
    (gain * coefficient) >> 16
}

impl Struck {
    pub(super) fn update(&mut self, bell: bool, pitch: i32, timbre: i32, color: i32, strike: bool) {
        let balance = (32767 - timbre) >> 8;
        let balance = (balance * balance) >> 7;
        if bell {
            let first = self.next_partial as usize;
            self.next_partial = (self.next_partial + 3) % 11;
            let update = if strike {
                self.gains = BELL_GAIN;
                self.phases.fill(1 << 30);
                0..11
            } else {
                first..(first + 3).min(11)
            };
            for i in update {
                let detune = color >> 7;
                let offset = BELL_PITCH[i] + if i % 2 == 1 { detune } else { -detune };
                self.increments[i] = increment(pitch + offset, 96000.) << 1;
            }
            if timbre < 32000 {
                for i in 0..11 {
                    self.gains[i] = decay(self.gains[i], balance, BELL_LONG[i], BELL_SHORT[i]);
                }
            }
        } else {
            if strike {
                self.targets = DRUM_GAIN;
                if self.gains[0] < 1024 {
                    self.phases[..6].fill(1 << 30);
                }
            } else if timbre < 32000 {
                for i in 0..6 {
                    self.targets[i] = decay(self.gains[i], balance, DRUM_LONG[i], DRUM_SHORT[i]);
                }
            }
            for (v, offset) in self.increments.iter_mut().zip(DRUM_PITCH) {
                *v = increment(pitch + offset, 96000.) << 1;
            }
            let cutoff = (pitch - 12 * 128 + (color >> 2)).clamp(0, 32767);
            self.cutoff =
                unsigned_wave(include_bytes!("tables/cutoff.u16le"), (cutoff as u32) << 16);
            self.harmonic_gain = if color < 12888 { color + 4096 } else { 16384 };
            self.noise_gain = ((color - 16384).max(0) * 12888) >> 14;
        }
    }

    pub(super) fn tick(&mut self, bell: bool, frame: u32, seed: &mut u32) -> i32 {
        if !frame.is_multiple_of(2) {
            return self.previous;
        }
        let sample = if bell {
            let mut sum = 0;
            for i in 0..11 {
                self.phases[i] = self.phases[i].wrapping_add(self.increments[i]);
                sum += (sine(self.phases[i]) * self.gains[i]) >> 17;
            }
            sum
        } else {
            crate::dsp::bipolar_noise(seed);
            let mut noise = i32::from((*seed >> 16) as i16).clamp(-16384, 16384);
            for low in &mut self.noise_lp {
                *low += ((noise - *low) * self.cutoff) >> 15;
                noise = *low;
            }
            let fade = (frame as i32 / 2 + 1) * (65536 / 24);
            let partials: [i32; 6] = std::array::from_fn(|i| {
                self.phases[i] = self.phases[i].wrapping_add(self.increments[i]);
                let gain = self.gains[i] + (((self.targets[i] - self.gains[i]) * fade) >> 15);
                (sine(self.phases[i]) * gain) >> 16
            });
            let first_noise = (partials[1] * noise) >> 8;
            let second_noise = (partials[3] * noise) >> 9;
            let harmonics = (partials.iter().sum::<i32>() * self.harmonic_gain) >> 14;
            if frame == 22 {
                self.gains[..6].copy_from_slice(&self.targets);
            }
            partials[0]
                + ((first_noise * (12288 - self.noise_gain)) >> 14)
                + ((second_noise * self.noise_gain) >> 14)
                + harmonics
        }
        .clamp(-32767, 32767);
        let midpoint = (self.previous + sample) >> 1;
        self.previous = sample;
        midpoint
    }
}
