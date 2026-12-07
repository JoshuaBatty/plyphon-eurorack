//! Glottal-pulse formant filters, SAM formants and LPC phonemes and words.

mod lpc;
use super::block::{frequency, Parameters, A0, SIZE};
use super::oscillator::{next_blep_sample, this_blep_sample, Ramp};
use super::SINE;
use crate::dsp::{
    filter::{dirty_tangent, Filter},
    lookup_pitch_ratio as ratio,
};
use bytemuck::{Pod, Zeroable};

fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Glottis {
    phase: f32,
    next: f32,
}

impl Glottis {
    fn tick(&mut self, f: f32) -> (f32, Option<f32>) {
        let mut value = self.next;
        self.phase += f;
        self.next = 0.;
        let reset = if self.phase >= 1. {
            self.phase -= 1.;
            let t = self.phase / f;
            value -= this_blep_sample(t);
            self.next -= next_blep_sample(t);
            Some(t)
        } else {
            None
        };
        self.next += self.phase;
        (value, reset)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Naive {
    pulse: Glottis,
    frequency: f32,
    lp: f32,
    last: f32,
    coloration: Filter,
    formants: [Filter; 5],
}

impl Naive {
    fn init(&mut self) {
        self.pulse.phase = 0.5;
        self.frequency = 0.001;
        self.lp = 1.;
        self.coloration.configure(dirty_tangent(800. / 48000.), 0.5);
    }

    fn fill(&mut self, p: &Parameters, f: f32, lanes: &mut [[f32; SIZE]; 2]) {
        let [main, exc] = lanes;
        let mut pitch = Ramp::new(&mut self.frequency, f.clamp(0.000001, 0.25), SIZE);
        for x in exc.iter_mut() {
            let (sample, _) = self.pulse.tick(pitch.next());
            self.lp += 0.25 * ((self.last - sample) - self.lp);
            self.last = sample;
            *x = self.coloration.tick(4. * self.lp).0 * 4.;
        }
        let data = include_bytes!("../tables/formants.u8");
        let phoneme = p.morph * 3.999;
        let register = p.timbre * 3.999;
        main.fill(0.);
        for (i, filter) in self.formants.iter_mut().enumerate() {
            let offset = ((phoneme as usize * 5 + register as usize) * 5 + i) * 2;
            let lookup = |field| {
                let at = |step: usize| data[offset + field + step] as f32;
                blend(
                    blend(at(0), at(10), register.fract()),
                    blend(at(50), at(60), register.fract()),
                    phoneme.fract(),
                )
            };
            let freq = A0 * ratio(lookup(0).min(160.) - 33.);
            let gain = lookup(1) / 256.;
            filter.configure(dirty_tangent(freq), 20.);
            for (y, &x) in main.iter_mut().zip(exc.iter()) {
                *y += gain * filter.tick(x).0;
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sam {
    pulse: Glottis,
    frequency: f32,
    lp: f32,
    phases: [u32; 3],
}

impl Sam {
    fn fill(&mut self, p: &Parameters, f: f32, lanes: &mut [[f32; SIZE]; 2]) {
        const AMPS: [f32; 16] = [
            0.03125, 0.03756299, 0.04515131, 0.05427259, 0.06523652, 0.07841532, 0.09425646,
            0.11329776, 0.1361857, 0.16369736, 0.19676682, 0.23651683, 0.28429697, 0.34172946,
            0.41076422, 0.4937451,
        ];
        let data = include_bytes!("../tables/sam.u8");
        let vowel = p.morph * 7.9999;
        let mut increments = [0; 3];
        let mut gains = [0.; 3];
        for i in 0..3 {
            let j = (vowel as usize * 3 + i) * 2;
            let x = blend(data[j] as f32, data[j + 6] as f32, vowel.fract());
            increments[i] = (x * (8. * (1. + p.timbre * 2.5) * 4294967296. / 48000.)) as u32;
            gains[i] = blend(
                AMPS[data[j + 1] as usize],
                AMPS[data[j + 7] as usize],
                vowel.fract(),
            );
        }
        let mut pitch = Ramp::new(&mut self.frequency, f.min(0.0625), SIZE);
        let [main, exc] = lanes;
        for (out, aux) in main.iter_mut().zip(exc) {
            let f = pitch.next();
            let (sample, reset) = self.pulse.tick(f);
            let d = sample - 0.5 - self.lp;
            self.lp += (16. * f).min(1.) * d;
            let mut sum = 0.;
            for (k, phase) in self.phases.iter_mut().enumerate() {
                *phase = match reset {
                    Some(t) => (t * increments[k] as f32) as u32,
                    None => phase.wrapping_add(increments[k]),
                };
                let j = (*phase >> 23) as usize * 4;
                sum += f32::from_le_bytes(SINE[j..j + 4].try_into().unwrap()) * gains[k];
            }
            *out = sum * (1. - self.pulse.phase);
            *aux = d;
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Speech {
    naive: Naive,
    sam: Sam,
    lpc: lpc::Lpc,
    bank_step: i32,
}

impl Speech {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        self.naive.init();
        self.lpc.init();
    }
    /// Returns the LPC word bank, or -1 while scanning phonemes.
    pub(super) fn bank(&mut self, harmonics: f32) -> i32 {
        let group = harmonics * 6.;
        if group <= 2. {
            return -1;
        }
        let v = (group - 2.) * 0.275 * 6. - 0.5;
        let offset = if v > self.bank_step as f32 { -0.1 } else { 0.1 };
        self.bank_step = ((v + offset + 0.5) as i32).clamp(0, 5);
        self.bank_step - 1
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        bank: i32,
        strike: bool,
        seed: &mut u32,
        accent: f32,
        expression: [f32; 2],
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let f = frequency(p.note);
        let group = p.harmonics * 6.;
        if group > 2. {
            let gain = if bank >= 0 && p.patched { accent } else { 1. };
            self.lpc
                .fill(p, bank, f, strike, seed, gain, expression, lanes);
            return;
        }
        let mut mix = if group <= 1. {
            // A voice trigger includes the high flag. The original naive and SAM
            // engines require a bare rising-edge flag for their consonant burst.
            self.naive.fill(p, f, lanes);
            group
        } else {
            self.lpc.fill(p, -1, f, strike, seed, 1., [0.; 2], lanes);
            2. - group
        };
        let smooth = |x: f32| x * (x * (3. - 2. * x));
        mix = smooth(smooth(mix));
        let mut sam = [[0.; SIZE]; 2];
        self.sam.fill(p, f, &mut sam);
        for (lane, other) in lanes.iter_mut().zip(sam) {
            for (sample, s) in lane.iter_mut().zip(other) {
                *sample = blend(*sample, s, mix);
            }
        }
    }
}
