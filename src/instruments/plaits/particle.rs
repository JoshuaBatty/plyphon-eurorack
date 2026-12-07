//! Six random impulse trains, resonant filters and a modulated all-pass network.

use super::block::{frequency, random, Parameters, SIZE};
use crate::dsp::{
    filter::{dirty_tangent, Filter},
    lookup_pitch_ratio as ratio,
};
use bytemuck::{Pod, Zeroable};

pub(super) const MEMORY: usize = 8192 * size_of::<i16>();

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Particles {
    filters: [Filter; 6],
    gains: [f32; 6],
    post: Filter,
    head: u32,
    lfo: [f32; 2],
    low: f32,
}

const LFO_F: f32 = 0.25 - (0.3 / 48000.) * 32.;
const LFO_C: f32 = 16. * LFO_F * (1. - 2. * LFO_F);

impl Particles {
    pub(super) fn init(&mut self, memory: &mut [f32]) {
        *self = Self::zeroed();
        self.lfo = [0.5, LFO_C * 0.25];
        memory.fill(0.);
    }
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        strike: bool,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
        memory: &mut [f32],
    ) {
        let f0 = frequency(p.note);
        let d = frequency(60. + p.timbre * p.timbre * 72.);
        let density = d * d * (1. / 6.);
        let gain = 1. / density;
        let q = ratio((p.morph - 0.5).max(0.) * 120.);
        let q = 0.5 + q * q;
        let spread = 48. * p.harmonics * p.harmonics;
        lanes.fill([0.; SIZE]);
        let [out, aux] = lanes;
        for (filter, pre_gain) in self.filters.iter_mut().zip(&mut self.gains) {
            let mut u = random(seed);
            if strike {
                u = density;
            }
            let mut fresh = true;
            for (o, a) in out.iter_mut().zip(aux.iter_mut()) {
                let mut x = 0.;
                if u <= density {
                    x = u * gain;
                    if fresh {
                        let f = (ratio(spread * (2. * random(seed) - 1.)) * f0).min(0.25);
                        *pre_gain = 0.5 / (q * f * density.sqrt()).sqrt();
                        filter.configure(dirty_tangent(f), q);
                        fresh = false;
                    }
                }
                *a += x;
                *o += filter.tick(*pre_gain * x).0;
                u = random(seed);
            }
        }
        self.post.configure(dirty_tangent(f0.min(0.49)), 0.5);
        let diffusion = (2. * (0.5 - p.morph).max(0.)).powi(2);
        let amount = 0.8 * diffusion * diffusion;
        let rt = 0.5 * diffusion + 0.25;
        let words: &mut [i16] = bytemuck::cast_slice_mut(memory);
        for out in out {
            let dry = self.post.tick(*out).1;
            self.head = self.head.wrapping_sub(1) & 8191;
            let lfo = if self.head & 31 == 0 {
                let y = self.lfo[0];
                self.lfo = [LFO_C * y - self.lfo[1], y];
                y + 0.5
            } else {
                self.lfo[1] + 0.5
            };
            let head = self.head as usize;
            // Each original reservation includes a guard word after its tail.
            let mut acc = dry;
            for (base, offset) in [(0, 125.), (127, 179.), (308, 268.), (578, 400. + 43. * lfo)] {
                acc = allpass(words, head, base, offset, acc, 0.625);
            }
            let delayed = read(words, head + 4688, 3070. + 340. * lfo);
            acc += delayed * rt;
            self.low += 0.75 * (acc - self.low);
            acc = allpass(words, head, 1023, 1652., self.low, -0.625);
            acc = allpass(words, head, 2677, 2009., acc, 0.625);
            words[(head + 4688) & 8191] = (acc * 4096.) as i16;
            *out = dry + amount * (2. * acc - dry);
        }
    }
}

fn read(words: &[i16], base: usize, offset: f32) -> f32 {
    let at = base + offset as usize;
    let x = f32::from(words[at & 8191]) / 4096.;
    x + offset.fract() * (f32::from(words[(at + 1) & 8191]) / 4096. - x)
}
fn allpass(words: &mut [i16], head: usize, base: usize, offset: f32, input: f32, g: f32) -> f32 {
    let delayed = read(words, head + base, offset);
    let sum = input + g * delayed;
    words[(head + base) & 8191] = (sum * 4096.) as i16;
    sum * (-g) + delayed
}
