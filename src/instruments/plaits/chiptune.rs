//! Hard-synced square chords, clocked arpeggios and an NES triangle bass.

use super::{
    block::{frequency, Parameters, SIZE},
    chord::{inversion, select_chord, CHORDS},
    oscillator::{NesTriangleOscillator, VariableShapeOscillator},
};
use crate::dsp::lookup_pitch_ratio as ratio;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Chip {
    voices: [VariableShapeOscillator; 5],
    bass: NesTriangleOscillator,
    chord: i32,
    sorted: [f32; 4],
    pattern: i32,
    note: i32,
    octave: i32,
    direction: i32,
    env: f32,
    aux_amount: f32,
}

impl Chip {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        self.direction = 1;
        // Four chord notes initialize the first four oscillators. The fifth
        // inversion lane starts with the zero frequency of an untouched oscillator.
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.init_square(if i == 4 { 0. } else { 0.01 });
        }
        self.bass.init();
        self.sort_chord();
    }

    fn sort_chord(&mut self) {
        self.sorted = CHORDS[self.chord as usize].map(|interval| {
            let mut r = ratio(interval);
            while r > 2. {
                r *= 0.5;
            }
            r
        });
        self.sorted.sort_unstable_by(f32::total_cmp);
    }
    fn clock(&mut self, n: i32, seed: &mut u32) {
        let mode = self.pattern / 3;
        let range = 1 << (self.pattern % 3);
        if n == 1 && range == 1 {
            self.note = 0;
            self.octave = 0;
            return;
        }
        if mode == 3 {
            loop {
                *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let octave = ((*seed >> 4) % range as u32) as i32;
                let note = ((*seed >> 20) % n as u32) as i32;
                if (octave, note) != (self.octave, self.note) {
                    self.octave = octave;
                    self.note = note;
                    break;
                }
            }
            return;
        }
        if mode == 0 {
            self.direction = 1;
        } else if mode == 1 {
            self.direction = -1;
        }
        self.note += self.direction;
        loop {
            if self.note >= n || self.note < 0 {
                self.octave += self.direction;
                self.note = if self.direction > 0 { 0 } else { n - 1 };
            }
            if self.octave < range && self.octave >= 0 {
                break;
            }
            self.octave = if self.direction > 0 { 0 } else { range - 1 };
            if mode != 2 {
                break;
            }
            self.direction = -self.direction;
            self.note = if self.direction > 0 { 1 } else { n - 2 };
            self.octave = if self.direction > 0 { 0 } else { range - 1 };
        }
    }

    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        strike: bool,
        seed: &mut u32,
        envelope: Option<f32>,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let f = frequency(p.note);
        let shape = p.morph * 0.995;
        let detune = if shape < 0.5 {
            0.51 + 0.98 * shape
        } else {
            1. + 16. * (shape - 0.5) * (shape - 0.5)
        };
        let [main, aux] = lanes;
        let mut transpose = 1.;
        if p.patched {
            if strike {
                select_chord(&mut self.chord, p.harmonics);
                let v = p.timbre * 12. - 0.5;
                self.pattern =
                    ((v + if v > self.pattern as f32 {
                        -0.075
                    } else {
                        0.075
                    } + 0.5) as i32)
                        .clamp(0, 11);
                self.sort_chord();
                let count = CHORDS[self.chord as usize]
                    .iter()
                    .filter(|&&x| !matches!(x, 0.01 | 7.01 | 11.99 | 12.))
                    .count();
                self.clock(count as i32, seed);
                self.env = 1.;
            }
            transpose = (1u32 << self.octave) as f32;
            let hz = f * self.sorted[self.note as usize] * transpose;
            self.voices[0].render(hz, hz * detune, 0.5, 1., main);
        } else {
            select_chord(&mut self.chord, p.harmonics);
            let mut pitches = [0.; 5];
            let mut levels = [0.; 5];
            inversion(self.chord, p.timbre, &mut pitches, &mut levels);
            main.fill(0.);
            for (i, v) in self.voices.iter_mut().enumerate() {
                let hz = f * pitches[i];
                v.render(hz, hz * detune, 0.5, 1., aux);
                let level = if i & 1 == 1 { -levels[i] } else { levels[i] };
                for (o, &x) in main.iter_mut().zip(aux.iter()) {
                    *o += x * level;
                }
            }
        }
        self.bass.render(f * 0.5 * transpose, aux);
        if let Some(envelope) = envelope {
            let s = envelope.abs();
            let decay = 1. - 2. / 48000. * ratio(60. * s) * s;
            let amount = (envelope * 20.).clamp(0., 1.);
            for (o, a) in main.iter_mut().zip(aux) {
                self.aux_amount += 0.01 * (amount - self.aux_amount);
                self.env *= decay;
                *o *= self.env;
                *a *= 1. + self.aux_amount * (self.env - 1.);
            }
        }
    }
}
