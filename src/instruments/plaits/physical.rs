//! Modal resonator and three rotating dispersive strings on Plaits' native clock.
use super::{
    block::{frequency, random, Parameters, SIZE},
    oscillator::Ramp,
};
use crate::dsp::{
    delay,
    filter::{dirty_tangent, fast_tangent, Filter},
    lookup_pitch_ratio as ratio, table,
};
use bytemuck::{Pod, Zeroable};
const STIFFNESS: &[u8; 65 * 4] = include_bytes!("tables/stiffness.f32le");
const SHIFT: &[u8; 257 * 4] = include_bytes!("tables/shift.f32le");
pub(super) const MEMORY: usize = 3 * (1024 + 256);

fn dust(value: f32, seed: &mut u32) -> f32 {
    let u = random(seed);
    if u < value {
        u * (1. / value)
    } else {
        0.
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Modal {
    states: [[f32; 2]; 24],
    pickup: [f32; 24],
    exciter: [f32; 2],
    structure: f32,
}

fn modal_filter(state: &mut [f32; 2], input: f32, g: f32, r_plus_g: f32, h: f32) -> (f32, f32) {
    let hp = (input - r_plus_g * state[0] - state[1]) * h;
    let bp = g * hp + state[0];
    state[0] = g * hp + bp;
    let lp = g * bp + state[1];
    state[1] = g * bp + lp;
    (bp, lp)
}

impl Modal {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        let offset = 0.25 - 0.015;
        let c = 16. * offset * (1. - 2. * offset);
        let (mut y, mut previous) = (0.5, c * 0.25);
        for v in &mut self.pickup {
            *v = (y + 0.5) * 0.25;
            (y, previous) = (c * y - previous, y);
        }
    }
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        strike: bool,
        accent: f32,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let sustain = !p.patched;
        self.structure += 0.01 * (p.harmonics - self.structure);
        let f0 = frequency(p.note);
        let density = p.timbre * p.timbre;
        let bright = p.timbre + 0.25 * accent * (1. - p.timbre);
        let damp = p.morph + 0.25 * accent * (1. - p.morph);
        let (range, base, q) = if sustain {
            (36., 4. * f0, 0.7)
        } else {
            (60., 2. * f0, 1.5)
        };
        let cutoff = (base * ratio((bright * (2. - bright) - 0.5) * range)).min(0.499);
        let g = fast_tangent(cutoff);
        let r = 1. / q;
        let h = 1. / (1. + r * g + g * g);
        let dust_f = 0.00005 + 0.99995 * density * density;
        let [out, aux] = lanes;
        out.fill(0.);
        for (i, sample) in aux.iter_mut().enumerate() {
            let impulse = if sustain {
                dust(dust_f, seed) * (4. - dust_f * 3.) * accent
            } else if i == 0 && strike {
                ((0.12 + 0.08 * accent) * (1. - damp * 0.5)) * ratio(cutoff * cutoff * 24.) / cutoff
            } else {
                0.
            };
            *sample = modal_filter(&mut self.exciter, impulse, g, r + g, h).1;
        }
        let mut stiffness = table(STIFFNESS, self.structure * 64.);
        let factor = if stiffness < 0. { 0.93 } else { 0.98 };
        let f = f0 * (1. / ((1. + stiffness) + stiffness * factor));
        let mut harmonic = f;
        let mut stretch = 1.;
        let qs = ratio(damp * 79.7);
        let mut q = 500. * qs * qs;
        let bright = bright * (1. - self.structure * 0.3) * (1. - damp * 0.3);
        let loss = bright * (2. - bright) * 0.85 + 0.15;
        for (states, pickups) in self
            .states
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(self.pickup.as_chunks::<4>().0)
        {
            let mut batch = [0.; SIZE];
            for (state, pickup) in states.iter_mut().zip(pickups) {
                let partial = (harmonic * stretch).min(0.499);
                let g = fast_tangent(partial);
                let r = 1. / (1. + partial * q);
                let h = 1. / (1. + r * g + g * g);
                let gain = pickup * (1. - 2. * partial);
                for (x, v) in aux.iter().zip(&mut batch) {
                    *v += gain * modal_filter(state, *x, g, r + g, h).0;
                }
                stretch += stiffness;
                stiffness *= factor;
                harmonic += f;
                q *= loss;
            }
            for (v, s) in out.iter_mut().zip(batch) {
                *v += s;
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Strings {
    voices: [StringVoice; 3],
    pitches: [f32; 3],
    pitch_delay: [f32; 16],
    pitch_head: u32,
    active: u32,
}

impl Strings {
    pub(super) fn init(&mut self, memory: &mut [f32]) {
        *self = Self::zeroed();
        self.pitches = [0.01; 3];
        self.active = 2;
        for voice in &mut self.voices {
            voice.delay = 100.;
        }
        memory.fill(0.);
    }
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        strike: bool,
        accent: f32,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
        memory: &mut [f32],
    ) {
        if strike {
            self.pitches[self.active as usize] = delay::at(&self.pitch_delay, self.pitch_head, 14);
            self.active = (self.active + 1) % 3;
        }
        let f0 = frequency(p.note);
        self.pitches[self.active as usize] = f0;
        delay::write(&mut self.pitch_delay, &mut self.pitch_head, f0);
        lanes.fill([0.; SIZE]);
        for (i, (voice, mem)) in self
            .voices
            .iter_mut()
            .zip(memory.as_chunks_mut::<1280>().0.iter_mut())
            .enumerate()
        {
            let active = i == self.active as usize;
            voice.render(
                p,
                self.pitches[i],
                accent,
                !p.patched && active,
                strike && active,
                seed,
                lanes,
                mem,
            );
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StringVoice {
    exciter: Filter,
    damping: Filter,
    dc: [f32; 2],
    delay: f32,
    dispersion: f32,
    bridge: f32,
    head: u32,
    ap_head: u32,
    remaining: u32,
    source: f32,
    output: [f32; 2],
}

impl StringVoice {
    #[allow(clippy::too_many_arguments)]
    fn render(
        &mut self,
        p: &Parameters,
        f0: f32,
        accent: f32,
        sustain: bool,
        strike: bool,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
        memory: &mut [f32],
    ) {
        let bright = p.timbre * p.timbre;
        let density = bright * bright;
        let mut bright = bright + 0.25 * accent * (1. - bright);
        let damp = p.morph + 0.25 * accent * (1. - p.morph);
        if sustain || strike {
            let cutoff = (4. * f0 * ratio((bright * (2. - bright) - 0.5) * 72.)).min(0.499);
            self.exciter
                .configure(dirty_tangent(cutoff), if sustain { 1. } else { 0.5 });
            self.remaining = (1. / f0) as u32;
        }
        let mut excitation = [0.; SIZE];
        let dust_f = 0.00005 + 0.99995 * density * density;
        let [out, aux] = lanes;
        for (x, v) in excitation.iter_mut().zip(aux) {
            let noise = if sustain {
                dust(dust_f, seed) * (8. - 6. * dust_f) * accent
            } else if self.remaining > 0 {
                self.remaining -= 1;
                2. * random(seed) - 1.
            } else {
                0.
            };
            *x = self.exciter.tick(noise).1;
            *v += *x;
        }
        let amount = if p.harmonics < 0.24 {
            (p.harmonics - 0.24) * 4.166
        } else if p.harmonics > 0.26 {
            (p.harmonics - 0.26) * 1.35135
        } else {
            0.
        };
        let dispersion = amount > 0.;
        let amount = amount.abs();
        let duration = (1. / f0).clamp(4., 1020.);
        let mut src = duration * f0;
        if src >= 0.9999 {
            src = 1.;
            self.source = 1.;
        }
        let mut cutoff = (12. + damp * damp * 60. + bright * 24.).min(84.);
        let mut damp_f = (f0 * ratio(cutoff)).min(0.499);
        if damp >= 0.95 {
            let t = 20. * (damp - 0.95);
            bright += t * (1. - bright);
            damp_f += t * (0.4999 - damp_f);
            cutoff += t * (128. - cutoff);
        }
        self.damping.configure(fast_tangent(damp_f), 0.5);
        let mut modulation = Ramp::new(&mut self.delay, duration * table(SHIFT, cutoff), SIZE);
        let point = amount * (2. - amount) * 0.225;
        let correction = ((160. / 48000.) * duration).clamp(1., 2.1);
        let noise = (4. * (amount - 0.75)).max(0.).powi(2) * 0.1;
        let smoothing = 0.06 + 0.94 * bright * bright;
        let curve = amount * amount * 0.01;
        let ap = -0.618 * amount / (0.15 + amount);
        let (line, stretch) = memory.split_at_mut(1024);
        for (x, v) in excitation.into_iter().zip(out) {
            self.source += src;
            if self.source > 1. {
                self.source -= 1.;
                let mut d = modulation.next();
                if dispersion {
                    self.dispersion += smoothing * ((random(seed) - 0.5) - self.dispersion);
                    d *= 1. + self.dispersion * noise;
                } else {
                    d *= 1. - self.bridge * curve;
                }
                let ap_delay = d * point;
                let main = d - ap_delay * (0.408 - point * 0.308) * correction;
                let s = if dispersion && ap_delay >= 4. && main >= 4. {
                    let dry = delay::read(line, self.head, main);
                    let delayed = delay::at(stretch, self.ap_head, ap_delay as i32);
                    let write = dry + ap * delayed;
                    delay::write(stretch, &mut self.ap_head, write);
                    -write * ap + delayed
                } else {
                    delay::hermite(line, self.head, d)
                };
                if !dispersion {
                    let value = s.abs() - 0.025;
                    self.bridge = (value.abs() + value) * if s > 0. { 1. } else { -1.5 };
                }
                let x = delay::dc_block((s + x).clamp(-20., 20.), &mut self.dc, 1. - 20. / 48000.);
                let actual = self.damping.tick(x).1;
                delay::write(line, &mut self.head, actual);
                self.output = [actual, self.output[0]];
            }
            *v += self.output[1] + (self.output[0] - self.output[1]) * self.source;
        }
    }
}
