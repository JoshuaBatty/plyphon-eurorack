//! Factory wavetable grains over integrated 256-sample waves.

use super::Envelope;
use crate::dsp::{hermite, semitones_to_ratio};
use bytemuck::{Pod, Zeroable};

const WAVES: &[u8; 12 * 16 * 260 * 2] = include_bytes!("tables/waves.i16le");

/// Wavetable parameters captured when a seed starts a grain.
pub(crate) struct WaveSettings {
    bank: u32,
    frequency: f32,
    quantizer: f32,
}

impl WaveSettings {
    pub(crate) fn new(bank: f32, quality: f32, pitch: f32, rate: f32) -> Self {
        let pitch = if pitch.is_finite() {
            pitch.clamp(-36., 36.)
        } else {
            0.
        };
        Self::at_frequency(
            bank,
            quality,
            semitones_to_ratio(pitch) * 130.81 * rate.recip(),
        )
    }

    pub(super) fn at_frequency(bank: f32, quality: f32, cycles_per_sample: f32) -> Self {
        Self {
            bank: bank.round().clamp(0., 11.) as u32,
            frequency: cycles_per_sample.min(0.25),
            quantizer: [16., 64., 128., 65536.][quality.round().clamp(0., 3.) as usize],
        }
    }

    pub(crate) fn start(
        &self,
        wave: f32,
        pan: f32,
        gain: f32,
        envelope: &Envelope,
        fraction: f32,
    ) -> WavetableGrain {
        let index = if wave.is_finite() {
            wave.clamp(0., 1.) * 15.
        } else {
            0.
        };
        let pan = if pan.is_finite() { pan } else { 0.5 };
        let mut grain = WavetableGrain {
            wave: self.bank * 16 + index as u32,
            blend: index.fract(),
            frequency: self.frequency,
            phase: fraction * self.frequency,
            env_phase: fraction * envelope.attack.recip(),
            scale: 1. / (self.frequency * 131072.),
            cutoff: (256. * self.frequency).min(1.),
            quantizer: self.quantizer,
            gains: [gain * (1. - pan) * (1. + pan), gain * pan * (2. - pan)],
            env_step: envelope.attack.recip(),
            ..WavetableGrain::zeroed()
        };
        grain.previous = read_wave(grain.wave, grain.blend, grain.phase);
        grain
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct WavetableGrain {
    wave: u32,
    blend: f32,
    phase: f32,
    frequency: f32,
    previous: f32,
    lp: f32,
    lp2: f32,
    scale: f32,
    cutoff: f32,
    quantizer: f32,
    gains: [f32; 2],
    stage: u32,
    env_phase: f32,
    env_step: f32,
    env_value: f32,
}

pub(super) fn read_wave(wave: u32, blend: f32, phase: f32) -> f32 {
    let p = phase * 256.;
    let at = |wave: u32| {
        let start = wave as usize * 260 + p as usize;
        let samples = WAVES.as_chunks::<2>().0;
        let taps = std::array::from_fn(|i| f32::from(i16::from_le_bytes(samples[start + i])));
        hermite(taps, p.fract())
    };
    let a = at(wave);
    // The final wave has four interpolation guards but no following wave.
    if blend == 0. {
        a
    } else {
        a + (at(wave + 1) - a) * blend
    }
}

impl WavetableGrain {
    pub(crate) fn active(&self) -> bool {
        self.env_step > 0.
    }

    pub(crate) fn render(
        &mut self,
        envelope: &Envelope,
        frozen: bool,
        fade: f32,
        output: &mut [f32; 2],
    ) {
        self.phase += self.frequency;
        if self.phase >= 1. {
            self.phase -= 1.;
        }
        let next = read_wave(self.wave, self.blend, self.phase);
        self.lp += self.cutoff * ((next - self.previous) * self.scale - self.lp);
        self.lp2 += self.cutoff * (self.lp - self.lp2);
        self.previous = next;
        let sample = (self.lp2 * self.quantizer).trunc() / self.quantizer;
        if !frozen {
            self.env_value = match self.stage {
                0 => envelope.curve(self.env_phase, self.env_phase),
                1 => 1.,
                _ => {
                    let t = 1. - self.env_phase;
                    envelope.curve(t, (t * t) * (t * t))
                }
            };
            self.env_phase += self.env_step;
            if self.env_phase >= 1. {
                let carry = (self.env_phase - 1.) / self.env_step;
                self.stage += 1;
                self.env_step = match self.stage {
                    1 => envelope.sustain.recip(),
                    2 => envelope.release.recip(),
                    _ => 0.,
                };
                self.env_phase = carry * self.env_step;
            }
        }
        for (out, gain) in output.iter_mut().zip(self.gains) {
            *out += sample * (self.env_value * fade) * gain;
        }
    }
}
