//! The two-pulse VOSIM oscillator and Braids' two speech engines.

use super::analog::{blep, shape_sample};
use super::digital::{cutoff, increment, sine, unsigned_wave, word, DRIVE};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 25;
const VOWEL: u32 = FIRST + 1;
const BELL: &[u8] = include_bytes!("tables/bell.u16le");
const FORMANT_SINE: &[u8] = include_bytes!("tables/formant-sine.i16le");
const FORMANT_SQUARE: &[u8] = include_bytes!("tables/formant-square.i16le");
const FILTERS: &[u8] = include_bytes!("tables/formants.i16le");

// Each phoneme has three frequencies followed by three amplitudes.
const VOWELS: [[i32; 6]; 9] = [
    [27, 40, 89, 15, 13, 1],
    [18, 51, 62, 13, 12, 6],
    [15, 69, 93, 14, 12, 7],
    [10, 84, 110, 13, 10, 8],
    [23, 44, 87, 15, 12, 1],
    [13, 29, 80, 13, 8, 0],
    [6, 46, 81, 12, 3, 0],
    [9, 51, 95, 15, 3, 0],
    [6, 73, 99, 7, 3, 14],
];
const CONSONANTS: [[i32; 6]; 8] = [
    [6, 54, 121, 9, 9, 0],
    [18, 50, 51, 12, 10, 5],
    [11, 24, 70, 13, 8, 0],
    [15, 69, 74, 14, 12, 7],
    [16, 37, 111, 14, 8, 1],
    [18, 51, 62, 14, 12, 6],
    [6, 26, 81, 5, 5, 5],
    [6, 73, 99, 7, 10, 14],
];

fn formant_grid(bank: usize, voice: i32, vowel: i32, band: usize) -> i32 {
    let index = bank * 125 + (voice >> 13) as usize * 25 + (vowel >> 13) as usize * 5 + band;
    let row = |i| {
        let a = word(FILTERS, i);
        a + (((word(FILTERS, i + 25) - a) * i32::from((voice << 3) as u16)) >> 16)
    };
    let a = row(index);
    a + (((row(index + 5) - a) * i32::from((vowel << 3) as u16)) >> 16)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Formants {
    phase: u32,
    pitch_increment: u32,
    phases: [u32; 3],
    steps: [u32; 3],
    levels: [i32; 3],
    consonant_frames: u32,
    seed: u32,
    noise: i32,
    low: [i32; 5],
    band: [i32; 5],
    cutoff: [i32; 5],
    level: i32,
    next_saw: i32,
    previous: i32,
}

impl Formants {
    pub(super) fn update(
        &mut self,
        model: u32,
        carrier: u32,
        timbre: i32,
        color: i32,
        strike: bool,
    ) {
        self.pitch_increment = carrier;
        match model {
            FIRST => {
                self.steps[0] = increment(timbre >> 1, 96000.);
                self.steps[1] = increment(color >> 1, 96000.);
            }
            VOWEL => {
                let shift = 200 + (color >> 6);
                if strike {
                    let index = ((self.random() + 1) & 7) as usize;
                    for i in 0..3 {
                        self.steps[i] = (CONSONANTS[index][i] * 4096 * shift) as u32;
                        self.levels[i] = CONSONANTS[index][i + 3];
                    }
                    self.noise = if index >= 6 { 4095 } else { 0 };
                    self.consonant_frames = 160;
                }
                if self.consonant_frames != 0 {
                    self.consonant_frames -= 1;
                } else {
                    let vowel = (timbre >> 12) as usize;
                    let balance = timbre & 4095;
                    let blend = |i: usize| {
                        VOWELS[vowel][i] * (4096 - balance) + VOWELS[vowel + 1][i] * balance
                    };
                    for i in 0..3 {
                        self.steps[i] = (blend(i) * shift) as u32;
                        self.levels[i] = blend(i + 3) >> 12;
                    }
                    self.noise = 0;
                }
            }
            _ => {
                self.level = formant_grid(1, color, timbre, 0);
                for i in 0..5 {
                    self.cutoff[i] =
                        i32::from(cutoff(formant_grid(0, color, timbre, i) + 1536) as i16);
                }
            }
        }
    }

    pub(super) fn start(&mut self) {
        self.seed = 33;
    }

    fn random(&mut self) -> i32 {
        crate::dsp::bipolar_noise(&mut self.seed);
        i32::from((self.seed >> 16) as i16)
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, sync: bool) -> i32 {
        if model > VOWEL {
            return self.filter_bank(frame);
        }
        self.phase = self.phase.wrapping_add(self.pitch_increment);
        for (phase, step) in self.phases.iter_mut().zip(self.steps) {
            *phase = phase.wrapping_add(step);
        }
        if model == FIRST {
            if sync {
                self.phase = 0;
            }
            let sample = 24576 + (sine(self.phases[0]) >> 1) + (sine(self.phases[1]) >> 2);
            let envelope = unsigned_wave(BELL, self.phase) >> 1;
            if self.phase < self.pitch_increment {
                self.phases = [0; 3];
                -24576
            } else {
                ((sample * envelope) >> 15) - 24576
            }
        } else {
            let indices = std::array::from_fn::<_, 3, _>(|i| {
                (((self.phases[i] >> 24) & 240) as i32 | self.levels[i]) as usize
            });
            let raw = word(FORMANT_SINE, indices[0])
                + word(FORMANT_SINE, indices[1])
                + word(FORMANT_SQUARE, indices[2]);
            let mut sample = (raw * (255 - (self.phase >> 24) as i32)) as i16;
            let phase_noise = self.random() * self.noise;
            if self.phase.wrapping_add(phase_noise as u32) < self.pitch_increment {
                self.phases = [0; 3];
                sample = 0;
            }
            shape_sample(DRIVE, i32::from(sample) + 32768)
        }
    }

    fn filter_bank(&mut self, frame: u32) -> i32 {
        if frame & 1 != 0 {
            return self.previous;
        }
        let inc = self.pitch_increment << 1;
        self.phase = self.phase.wrapping_add(inc);
        let mut sample = self.next_saw;
        self.next_saw = 0;
        if self.phase < inc {
            let (first, next) = blep(self.phase / (inc >> 16).max(1));
            sample -= first;
            self.next_saw -= next;
        }
        self.next_saw += (self.phase >> 17) as i32;
        let mut out = 0;
        for i in 0..5 {
            let notch = sample - (self.band[i] >> 6);
            self.low[i] = (self.low[i] + (self.cutoff[i].wrapping_mul(self.band[i]) >> 15))
                .clamp(-32767, 32767);
            let high = notch - self.low[i];
            self.band[i] =
                (self.band[i] + (self.cutoff[i].wrapping_mul(high) >> 15)).clamp(-32767, 32767);
            out += (self.band[i] * self.level) >> 17;
        }
        let previous = self.previous;
        self.previous = out.clamp(-32767, 32767);
        (previous + self.previous) >> 1
    }
}
