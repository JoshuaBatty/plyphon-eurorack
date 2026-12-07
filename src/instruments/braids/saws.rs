//! Seven detuned saws and a saw through a fractional feedback comb.

use super::analog::{shape_sample, Oscillator, SAW};
use super::digital::{cutoff, increment, DRIVE};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 28;
const DELAYS: &[u8] = include_bytes!("tables/delays.u32le");

pub(super) fn delay(pitch: i32) -> u32 {
    let pitch = pitch.min(16384);
    let rel = pitch - 16384;
    let position = rel.rem_euclid(1536) as usize;
    let index = position >> 4;
    let read = |i: usize| u32::from_le_bytes(DELAYS[i * 4..][..4].try_into().unwrap());
    let a = read(index);
    let delta = read(index + 1).wrapping_sub(a) as i32;
    let value = a.wrapping_add((delta.wrapping_mul((position & 15) as i32) >> 4) as u32);
    value.wrapping_shr((12 + rel.div_euclid(1536)) as u32)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Saws {
    phases: [u32; 7],
    steps: [u32; 7],
    seed: u32,
    low: i32,
    band: i32,
    cutoff: i32,
    oscillator: Oscillator,
    pitch: i32,
    time: u32,
    index: u32,
    resonance: i32,
    line: [i16; 8192],
}

impl Saws {
    pub(super) fn start(&mut self) {
        self.seed = 33;
    }

    pub(super) fn update(
        &mut self,
        model: u32,
        pitch: i32,
        raw_pitch: i32,
        timbre: i32,
        color: i32,
        strike: bool,
    ) {
        if model == FIRST {
            let detune = ((timbre + 1024) * (timbre + 1024)) >> 9;
            for (i, step) in self.steps.iter_mut().enumerate() {
                let offset = detune * (i as i32 - 3);
                let p = pitch + (offset >> 16);
                let a = increment(p, 96000.) as i32;
                let b = increment(p + 1, 96000.) as i32;
                *step = a.wrapping_add((b - a).wrapping_mul(offset & 65535) >> 16) as u32;
            }
            if strike {
                for phase in &mut self.phases[1..] {
                    crate::dsp::bipolar_noise(&mut self.seed);
                    *phase = self.seed;
                }
            }
            let slope = if color < 10922 { 24 } else { 12 };
            self.cutoff = cutoff(pitch + (((color - 10922) * slope) >> 5));
        } else {
            self.oscillator.update(SAW, raw_pitch, 0, 0);
            self.pitch = (self.pitch * 15 + pitch + ((timbre - 16384) >> 1)) >> 4;
            self.time = delay(self.pitch).min(8192 << 16);
            self.resonance = shape_sample(DRIVE, color * 2);
        }
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, sync: bool) -> i32 {
        if model == FIRST {
            if sync {
                self.phases[1..].fill(0);
            }
            let mut sum = -28672;
            for (phase, step) in self.phases.iter_mut().zip(self.steps) {
                *phase = phase.wrapping_add(step);
                sum += (*phase >> 19) as i32;
            }
            let sample = shape_sample(DRIVE, sum + 32768);
            let notch = sample - (self.band.wrapping_mul(65534) >> 15);
            self.low =
                (self.low + (self.cutoff.wrapping_mul(self.band) >> 15)).clamp(-32767, 32767);
            let high = notch - self.low;
            self.band = self.band.wrapping_add(self.cutoff.wrapping_mul(high) >> 15);
            high.clamp(-32767, 32767)
        } else {
            let (input, _) = self.oscillator.tick(u8::from(sync), frame);
            let offset = self.index.wrapping_sub(self.time >> 16);
            let a = i32::from(self.line[(offset & 8191) as usize]);
            let b = i32::from(self.line[(offset.wrapping_sub(1) & 8191) as usize]);
            let delayed = a + (((b - a) * ((self.time & 65535) as i32 >> 1)) >> 15);
            let feedback = ((delayed * self.resonance) >> 15) + (input >> 1);
            self.line[self.index as usize] = feedback.clamp(-32767, 32767) as i16;
            self.index = (self.index + 1) & 8191;
            ((input + delayed * 2) >> 1).clamp(-32767, 32767)
        }
    }
}
