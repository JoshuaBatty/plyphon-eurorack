//! Five oscillator lanes crossfade drawbar registrations and fifteen factory waves.
use super::{
    block::{frequency, Parameters, SIZE},
    oscillator::{Ramp, StringSynthOscillator},
    wavetable::wave_sample,
};
use bytemuck::{Pod, Zeroable};
const CHORD_NUM_VOICES: usize = 5;
const CHORD_NUM_NOTES: usize = 4;
const CHORD_NUM_HARMONICS: usize = 3;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Chord {
    divide_down: [StringSynthOscillator; 5],
    scans: [Scan; 5],
    morph: f32,
    timbre: f32,
    chord: i32,
}
impl Chord {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        for osc in &mut self.divide_down {
            osc.init();
        }
    }
    pub(super) fn fill(&mut self, p: &Parameters, lanes: &mut [[f32; SIZE]; 2]) {
        self.morph += 0.1 * (p.morph - self.morph);
        self.timbre += 0.1 * (p.timbre - self.timbre);
        let index = p.harmonics * 1.02 * 11. - 0.5;
        let offset = if index > self.chord as f32 {
            -0.075
        } else {
            0.075
        };
        self.chord = ((index + offset + 0.5) as i32).clamp(0, 10);
        let mut harmonics = [0.; 8];
        compute_registration((1. - self.morph * 2.15).max(0.), &mut harmonics);
        let mut ratios = [0.; 5];
        let mut amps = [0.; 5];
        let mask = self.inversion(self.timbre, &mut ratios, &mut amps);
        lanes.fill([0.; SIZE]);
        let f0 = frequency(p.note) * 0.998;
        let waveform = ((self.morph - 0.535) * 2.15).max(0.);
        for i in 0..5 {
            let dest = &mut lanes[usize::from(mask & (1 << i) != 0)];
            let wt = (50. * (self.morph - FADE_POINT[i])).clamp(0., 1.);
            let f = f0 * ratios[i];
            let organ = (1. - wt) * (4. - f * 32.).clamp(0., 1.);
            if wt > 0. {
                self.scans[i].render(f * 1.004, amps[i] * wt, waveform, dest);
            }
            if organ > 0. {
                self.divide_down[i].render(f, &harmonics, amps[i] * organ, dest);
            }
        }
        let [out, aux] = lanes;
        for (o, a) in out.iter_mut().zip(aux) {
            *o += *a;
            *a *= 3.;
        }
    }
    fn inversion(&self, mut inversion: f32, ratios: &mut [f32], amplitudes: &mut [f32]) -> i32 {
        inversion *= (CHORD_NUM_NOTES * 5) as f32;

        let inversion_integral = inversion as usize;
        let inversion_fractional = inversion - (inversion_integral as f32);

        let num_rotations = inversion_integral / CHORD_NUM_NOTES;
        let rotated_note = inversion_integral % CHORD_NUM_NOTES;

        const BASE_GAIN: f32 = 0.25;

        let mut mask = 0;

        for (i, interval) in CHORDS[self.chord as usize].into_iter().enumerate() {
            let transposition = 0.25
                * (1 << ((CHORD_NUM_NOTES - 1 + inversion_integral - i) / CHORD_NUM_NOTES)) as f32;
            let target_voice =
                (i.wrapping_sub(num_rotations).wrapping_add(CHORD_NUM_VOICES)) % CHORD_NUM_VOICES;
            let previous_voice =
                (target_voice.wrapping_sub(1).wrapping_add(CHORD_NUM_VOICES)) % CHORD_NUM_VOICES;

            let ratio = crate::dsp::lookup_pitch_ratio(interval);

            #[allow(clippy::comparison_chain)]
            if i == rotated_note {
                ratios[target_voice] = ratio * transposition;
                ratios[previous_voice] = ratios[target_voice] * 2.0;
                amplitudes[previous_voice] = BASE_GAIN * inversion_fractional;
                amplitudes[target_voice] = BASE_GAIN * (1.0 - inversion_fractional);
            } else if i < rotated_note {
                ratios[previous_voice] = ratio * transposition;
                amplitudes[previous_voice] = BASE_GAIN;
            } else {
                ratios[target_voice] = ratio * transposition;
                amplitudes[target_voice] = BASE_GAIN;
            }

            if i == 0 {
                if i >= rotated_note {
                    mask |= 1 << target_voice;
                }
                if i <= rotated_note {
                    mask |= 1 << previous_voice;
                }
            }
        }

        mask
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Scan {
    phase: f32,
    frequency: f32,
    amplitude: f32,
    wave: f32,
    low: f32,
    diff: f32,
    previous: f32,
}
impl Scan {
    fn render(&mut self, f: f32, amp: f32, wave: f32, out: &mut [f32; SIZE]) {
        const WAVES: [usize; 15] = [
            177, 182, 180, 48, 49, 50, 55, 167, 166, 165, 164, 163, 162, 161, 160,
        ];
        let f = f.clamp(0.0000001, 0.25);
        let mut fm = Ramp::new(&mut self.frequency, f, SIZE);
        let mut am = Ramp::new(
            &mut self.amplitude,
            amp * (1. - 2. * f) * (1. / (f * 131072.)),
            SIZE,
        );
        let mut wm = Ramp::new(&mut self.wave, wave * (15. - 1.0001), SIZE);
        for o in out {
            let f = fm.next();
            let cutoff = (f * 128.).min(1.);
            self.phase += f;
            if self.phase >= 1. {
                self.phase -= 1.;
            }
            let pos = self.phase * 128.;
            let w = wm.next();
            let read = |i| {
                let a = wave_sample(i, pos as usize);
                a + (wave_sample(i, pos as usize + 1) - a) * pos.fract()
            };
            let a = read(WAVES[w as usize]);
            let s = a + (read(WAVES[w as usize + 1]) - a) * w.fract();
            self.diff += cutoff * ((s - self.previous) - self.diff);
            self.previous = s;
            self.low += cutoff * (self.diff - self.low);
            *o += am.next() * self.low;
        }
    }
}
const CHORDS: [[f32; CHORD_NUM_NOTES]; 11] = [
    [0.00, 0.01, 11.99, 12.00], // OCT
    [0.00, 7.00, 7.01, 12.00],  // 5
    [0.00, 5.00, 7.00, 12.00],  // sus4
    [0.00, 3.00, 7.00, 12.00],  // m
    [0.00, 3.00, 7.00, 10.00],  // m7
    [0.00, 3.00, 10.00, 14.00], // m9
    [0.00, 3.00, 10.00, 17.00], // m11
    [0.00, 2.00, 9.00, 16.00],  // 69
    [0.00, 4.00, 11.00, 14.00], // M9
    [0.00, 4.00, 7.00, 11.00],  // M7
    [0.00, 4.00, 7.00, 12.00],  // M
];

fn compute_registration(mut registration: f32, amplitudes: &mut [f32]) {
    registration *= REGISTRATION_TABLE_SIZE as f32 - 1.001;
    let registration_integral = registration as usize;
    let registration_fractional = registration - (registration_integral as f32);

    for (i, amplitude) in amplitudes
        .iter_mut()
        .enumerate()
        .take(CHORD_NUM_HARMONICS * 2)
    {
        let a = REGISTRATIONS[registration_integral][i];
        let b = REGISTRATIONS[registration_integral + 1][i];
        *amplitude = a + (b - a) * registration_fractional;
    }
}

const REGISTRATION_TABLE_SIZE: usize = 8;

const REGISTRATIONS: [[f32; CHORD_NUM_HARMONICS * 2]; REGISTRATION_TABLE_SIZE] = [
    [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],    // Square
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],    // Saw
    [0.5, 0.0, 0.5, 0.0, 0.0, 0.0],    // Saw + saw
    [0.33, 0.0, 0.33, 0.0, 0.33, 0.0], // Full saw
    [0.33, 0.0, 0.0, 0.33, 0.0, 0.33], // Full saw + square hybrid
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.5],    // Saw + high square harmo
    [0.0, 0.5, 0.0, 0.0, 0.0, 0.5],    // Square + high square harmo
    [0.0, 0.1, 0.1, 0.0, 0.2, 0.6],    // // Saw+square + high harmo
];

const FADE_POINT: [f32; CHORD_NUM_VOICES] = [0.55, 0.47, 0.49, 0.51, 0.53];
