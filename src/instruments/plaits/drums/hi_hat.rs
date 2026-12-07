//! Six square waves on OUT and three pairs of ring-modulated oscillators on AUX.

use super::*;
use crate::dsp::filter::accurate_tangent;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Oscillator {
    phase: f32,
    next: f32,
    frequency: f32,
    high: u32,
}

impl Oscillator {
    fn render(&mut self, target: f32, square: bool) -> [f32; SIZE] {
        let mut frequency = Ramp::new(&mut self.frequency, target.clamp(1e-6, 0.25), SIZE);
        std::array::from_fn(|_| {
            let f = frequency.next();
            self.phase += f;
            let mut sample = self.next;
            self.next = 0.;
            if square && self.high == 0 && self.phase >= 0.5 {
                let t = (self.phase - 0.5) / f;
                sample += 0.5 * t * t;
                self.next -= 0.5 * (1. - t) * (1. - t);
                self.high = 1;
            }
            if self.phase >= 1. {
                self.phase -= 1.;
                let t = self.phase / f;
                sample -= 0.5 * t * t;
                self.next += 0.5 * (1. - t) * (1. - t);
                self.high = 0;
            }
            self.next += if square { self.high as f32 } else { self.phase };
            2. * sample - 1.
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Channel {
    envelope: f32,
    noise_phase: f32,
    noise: f32,
    sustain: f32,
    color: Filter,
    high_pass: Filter,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in super::super) struct HiHat {
    phases: [u32; 6],
    oscillators: [Oscillator; 6],
    channels: [Channel; 2],
}

impl HiHat {
    pub(in super::super) fn new() -> Self {
        Self {
            oscillators: [Oscillator {
                phase: 0.5,
                frequency: 0.001,
                high: 1,
                next: 0.,
            }; 6],
            ..Self::zeroed()
        }
    }
    pub(in super::super) fn fill(
        &mut self,
        p: &Parameters,
        strike: bool,
        accent: f32,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let f0 = frequency(p.note);
        let inc = [1., 1.304, 1.466, 1.787, 1.932, 2.536]
            .map(|ratio| ((2. * f0 * ratio).min(0.499) * 4294967296.) as u32);
        for sample in &mut lanes[0] {
            let mut high = 0;
            for (phase, step) in self.phases.iter_mut().zip(inc) {
                *phase = phase.wrapping_add(step);
                high += *phase >> 31;
            }
            *sample = 0.33 * high as f32 - 1.;
        }
        let ratio = (2. * f0) / (0.01 + 2. * f0);
        lanes[1].fill(0.);
        for (pair, [a, b]) in self.oscillators.as_chunks_mut::<2>().0.iter_mut().zip([
            [200., 7530.],
            [510., 8075.],
            [730., 10500.],
        ]) {
            let square = pair[0].render(a / 48000. * ratio, true);
            let saw = pair[1].render(b / 48000. * ratio, false);
            for ((sample, sq), sw) in lanes[1].iter_mut().zip(square).zip(saw) {
                *sample += sq * sw;
            }
        }
        let cutoff = (150. / 48000. * semitones_to_ratio(p.timbre * 72.)).min(16000. / 48000.);
        let g = accurate_tangent(cutoff);
        let noise = p.harmonics * p.harmonics;
        let clock = (f0 * (16. + 16. * (1. - noise))).min(0.5);
        let decay = 1. - 0.003 * semitones_to_ratio(-84. * p.morph);
        let tail = 1. - 0.0025 * semitones_to_ratio(-36. * p.morph);
        for (i, (channel, lane)) in self.channels.iter_mut().zip(lanes).enumerate() {
            if strike {
                channel.envelope = (1.5 + 0.5 * (1. - p.morph)) * (0.3 + 0.7 * accent);
            }
            channel
                .color
                .configure(g, if i == 0 { 3. + 3. * p.timbre } else { 1. });
            channel.high_pass.configure(g, 0.5);
            let mut sustain = Ramp::new(&mut channel.sustain, accent * p.morph, SIZE);
            for sample in lane {
                let band = channel.color.tick(*sample).0;
                channel.noise_phase += clock;
                if channel.noise_phase >= 1. {
                    channel.noise_phase -= 1.;
                    channel.noise = random(seed) - 0.5;
                }
                let mixed = band + noise * (channel.noise - band);
                channel.envelope *= if i == 0 || channel.envelope > 0.5 {
                    decay
                } else {
                    tail
                };
                let gain = if p.patched {
                    channel.envelope
                } else {
                    sustain.next()
                };
                let input = if i == 0 {
                    let swing = mixed * if mixed > 0. { 4. } else { 0.1 };
                    (swing / (1. + swing.abs()) + 0.1) * gain
                } else {
                    mixed * gain
                };
                *sample = channel.high_pass.multimode(input).0;
            }
        }
    }
}
