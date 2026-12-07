//! Ten-stage lattice speech synthesizer and the original 8 kHz LPC playback clock.

use super::{blend, next_blep_sample, this_blep_sample, Parameters, Ramp, SIZE};
use crate::dsp::lookup_pitch_ratio as ratio;
use bytemuck::{Pod, Zeroable};

const VOWELS: &[u8] = include_bytes!("../tables/lpc-phonemes.bin");
const FRAMES: &[u8] = include_bytes!("../tables/lpc-frames.bin");
const WORDS: &[u8] = include_bytes!("../tables/lpc-words.u16le");
const PULSE: &[u8] = include_bytes!("../tables/lpc-excitation.i8");

fn word(i: usize) -> usize {
    u16::from_le_bytes([WORDS[i * 2], WORDS[i * 2 + 1]]) as usize
}

struct Frames {
    data: &'static [u8],
    count: usize,
    boundaries: usize,
    words: usize,
}
impl Frames {
    fn select(bank: i32) -> Self {
        if bank < 0 {
            return Self {
                data: VOWELS,
                count: 5,
                boundaries: 0,
                words: 0,
            };
        }
        let offset = bank as usize * 3;
        let frame = word(offset);
        let boundaries = word(offset + 1) + 15;
        let words = word(offset + 2);
        Self {
            data: &FRAMES[frame * 14..],
            count: word(boundaries + words),
            boundaries,
            words,
        }
    }
    fn bounds(&self, address: f32) -> (i32, i32) {
        let i = (address * self.words as f32) as usize;
        let b = self.boundaries + i.min(self.words - 1);
        (word(b) as i32, word(b + 1) as i32 - 1)
    }
    fn read(&self, i: usize) -> [f32; 13] {
        let bytes = &self.data[i * 14..][..14];
        let mut values = [0.; 13];
        let energy = bytes[0] as f32 / 256.;
        if bytes[1] == 0 {
            values[1] = energy;
        } else {
            values[0] = 1. / bytes[1] as f32;
            values[2] = energy;
        }
        for j in 0..2 {
            values[3 + j] =
                i16::from_le_bytes([bytes[2 + 2 * j], bytes[3 + 2 * j]]) as f32 / 32768.;
        }
        for j in 0..8 {
            values[5 + j] = bytes[6 + j] as i8 as f32 / 128.;
        }
        values
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Lpc {
    coeff: [f32; 13],
    lattice: [f32; 10],
    phase: f32,
    next_pulse: f32,
    pulse_index: u32,
    clock: f32,
    last: [f32; 2],
    next: [f32; 2],
    gain: f32,
    playback: i32,
    end: i32,
    remaining: u32,
    bank: i32,
}

impl Lpc {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        self.coeff[0] = 0.0125;
        self.playback = -1;
        self.bank = -1;
    }

    fn play(&mut self, frames: &Frames, address: f32) {
        let mut a = frames.read(address as usize);
        let mut b = if address.fract() > 0. {
            frames.read(address as usize + 1)
        } else {
            a
        };
        if a[0] == 0. {
            a[0] = self.coeff[0];
        }
        if b[0] == 0. {
            b[0] = self.coeff[0];
        }
        for ((c, x), y) in self.coeff.iter_mut().zip(a).zip(b) {
            *c = blend(x, y, address.fract());
        }
    }

    fn tick(&mut self, prosody: f32, pitch: f32, seed: &mut u32) -> [f32; 2] {
        let f = (blend(0.0125, self.coeff[0], prosody) * pitch).clamp(0., 0.5);
        let mut pulse = self.next_pulse;
        self.next_pulse = 0.;
        self.phase += f;
        if self.phase >= 1. {
            self.phase -= 1.;
            let t = self.phase / f;
            let sub = (32. * t) as u32;
            if self.pulse_index < PULSE.len() as u32 {
                let s =
                    PULSE[(self.pulse_index - sub) as usize] as i8 as f32 / 128. * self.coeff[2];
                pulse -= s * this_blep_sample(t);
                self.next_pulse -= s * next_blep_sample(t);
            }
            self.pulse_index = sub;
        }
        if let Some(&s) = PULSE.get(self.pulse_index as usize) {
            self.next_pulse += s as i8 as f32 / 128. * self.coeff[2];
            self.pulse_index += 32;
        }
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = if ((*seed >> 16) as i16) > 0 {
            self.coeff[1]
        } else {
            -self.coeff[1]
        };
        let mut e = [0.; 11];
        e[10] = (noise + pulse) * 1.5;
        for i in (0..10).rev() {
            e[i] = e[i + 1] - self.coeff[3 + i] * self.lattice[i];
        }
        e[0] = e[0].clamp(-2., 2.);
        for i in (1..10).rev() {
            self.lattice[i] = self.lattice[i - 1] + self.coeff[2 + i] * e[i - 1];
        }
        self.lattice[0] = e[0];
        [e[0], e[10]]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        bank: i32,
        f: f32,
        strike: bool,
        seed: &mut u32,
        gain: f32,
        expression: [f32; 2],
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let [prosody, speed] = expression;
        let r = ratio((p.timbre - 0.5) * 36.);
        let rate = r / 6.;
        let pitch = f / (r * 100. / super::super::HARDWARE_RATE as f32);
        let stretch = ratio(-speed * 24. + (p.timbre - p.timbre.clamp(0.4, 0.6)) * -45.);
        let frames = Frames::select(bank);
        if bank >= 0 && bank != self.bank {
            self.bank = bank;
            self.playback = -1;
            self.end = -1;
        }
        if strike {
            (self.playback, self.end) = if bank < 0 {
                let i = 5 + (((p.morph + 3. * p.timbre + 7. * f) * 8.) as i32) % 10;
                (i, i + 1)
            } else {
                frames.bounds(p.morph)
            };
            self.remaining = 0;
        }
        if self.playback < 0 && self.remaining == 0 {
            self.play(&frames, p.morph * (frames.count as f32 - 1.0001));
        } else {
            if self.remaining == 0 {
                self.play(&frames, self.playback as f32);
                self.remaining = (1200. * stretch) as u32;
                self.playback += 1;
                if self.playback >= self.end {
                    self.playback = if bank < 0 || !p.patched { -1 } else { self.end };
                }
            }
            self.remaining = self.remaining.saturating_sub(SIZE as u32);
        }
        let mut previous_gain = self.gain;
        let mut gain = Ramp::new(&mut previous_gain, gain, SIZE);
        let [main, exc] = lanes;
        for (out, aux) in main.iter_mut().zip(exc) {
            let mut output = self.next;
            self.next = [0.; 2];
            self.clock += rate;
            if self.clock >= 1. {
                self.clock -= 1.;
                let t = self.clock / rate;
                let new = self.tick(prosody, pitch, seed);
                for lane in 0..2 {
                    let delta = new[lane] - self.last[lane];
                    output[lane] += delta * this_blep_sample(t);
                    self.next[lane] += delta * next_blep_sample(t);
                }
                self.last = new;
            }
            let gain = gain.next();
            for lane in 0..2 {
                self.next[lane] += self.last[lane];
            }
            *out = gain * output[0];
            *aux = gain * output[1];
        }
        self.gain = previous_gain;
    }
}
