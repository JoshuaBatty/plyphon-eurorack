//! Two clocked noise sources and the Plaits resonant multimode outputs.

use super::{finite_control, Trigger, HARDWARE_RATE};
use crate::dsp::{
    bipolar_noise,
    filter::{accurate_tangent, Filter},
    held_sample_width, lookup_pitch_ratio,
};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const BLOCK: usize = 12;

fn frequency(note: f32) -> f32 {
    (55. / HARDWARE_RATE as f32 * 0.25) * lookup_pitch_ratio(note - 9.)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ClockedNoise {
    phase: f32,
    held: f32,
    next: f32,
    frequency: f32,
}

impl ClockedNoise {
    fn render(&mut self, sync: bool, target: f32, seed: &mut u32) -> [f32; BLOCK] {
        let step = (target.clamp(0., 1.) - self.frequency) / BLOCK as f32;
        if sync {
            self.phase = 1.;
        }
        std::array::from_fn(|_| {
            self.frequency += step;
            let raw = bipolar_noise(seed);
            let mut value = self.next;
            self.next = 0.;
            self.phase += self.frequency;
            if self.phase >= 1. {
                self.phase -= 1.;
                let t = self.phase / self.frequency;
                let change = raw - self.held;
                value += change * (0.5 * t * t);
                self.next = change * (-0.5 * (1. - t) * (1. - t));
                self.held = raw;
            }
            self.next += self.held;
            let mix = (4. * (self.frequency - 0.25)).clamp(0., 1.);
            value + mix * (raw - value)
        })
    }
}

struct Settings {
    filter: [f32; 4],
    clocks: [f32; 2],
    patched: bool,
}

impl Settings {
    fn read(ctx: &ProcessCtx<'_>) -> Self {
        let hz = finite_control(ctx, 0, 220.).clamp(8., 16000.);
        let harmonics = finite_control(ctx, 1, 0.4).clamp(0., 1.);
        let timbre = finite_control(ctx, 2, 0.35).clamp(0., 1.);
        let morph = finite_control(ctx, 3, 0.5).clamp(0., 1.);
        let patched = ctx.ins.len() == 9 && ctx.ins.control(6).round() == 1.;
        let lowest = if patched { -24. } else { 0. };
        let note = 69. + 12. * (hz / 440.).log2();
        let f0 = frequency(note);
        let f1 = frequency(note + harmonics * 48. - 24.);
        let clock = frequency(timbre * (128. - lowest) + lowest);
        Self {
            filter: [f0, f1, 0.5 * lookup_pitch_ratio(morph * 120.), harmonics],
            clocks: [clock, clock * f1 / f0],
            patched,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Noise {
    remaining: f64,
    clocks: [ClockedNoise; 2],
    filters: [Filter; 2],
    trigger: Trigger,
    previous: [f32; 4],
    peak: [f32; 2],
    block: [[f32; 2]; BLOCK],
    frame: u32,
    seed: u32,
}

impl Noise {
    pub(super) fn new() -> Self {
        Self {
            clocks: [ClockedNoise {
                frequency: 0.001,
                ..ClockedNoise::zeroed()
            }; 2],
            peak: [0.5; 2],
            frame: BLOCK as u32 - 1,
            seed: 0x21,
            ..Self::zeroed()
        }
    }

    fn fill(&mut self, settings: &Settings) {
        let sync = self.trigger.tick();
        // Each source draws twelve consecutive random words before the next source runs.
        let a = self.clocks[0].render(sync, settings.clocks[0], &mut self.seed);
        let b = self.clocks[1].render(sync, settings.clocks[1], &mut self.seed);
        let steps: [f32; 4] =
            std::array::from_fn(|i| (settings.filter[i] - self.previous[i]) / BLOCK as f32);
        for (frame, (a, b)) in self.block.iter_mut().zip(a.into_iter().zip(b)) {
            for (v, step) in self.previous.iter_mut().zip(steps) {
                *v += step;
            }
            let [f0, f1, q, mode] = self.previous;
            let gain = 1. / ((0.5 + q) * 40. * f0).sqrt();
            self.filters[0].configure(accurate_tangent(f0), q);
            self.filters[1].configure(accurate_tangent(f1), q);
            // The first bandpass uses the same input and integrator states as the main output.
            let (hp, bp, lp) = self.filters[0].multimode(a * gain);
            let balance = 1. - 2. * mode;
            frame[0] =
                balance.min(0.) * hp + (1. - 2. * (mode - 0.5).abs()) * bp + balance.max(0.) * lp;
            frame[1] = bp + self.filters[1].tick(b * gain).0;
            for (sample, peak) in frame.iter_mut().zip(&mut self.peak) {
                let level = sample.abs();
                *peak += (level - *peak) * if level > *peak { 0.05 } else { 0.00002 };
                *sample = *sample * peak.max(1.).recip() * 0.8;
            }
        }
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let settings = Settings::read(ctx);
        let gates = if settings.patched {
            ctx.ins.audio(5)
        } else {
            &[]
        };
        let dc = if settings.patched {
            ctx.ins.control(5)
        } else {
            0.
        };
        if !settings.patched {
            self.trigger = Trigger::zeroed();
        }
        let rate = ctx.audio.sample_rate.max(1.);
        let Some((main, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        for (i, (a, b)) in main.iter_mut().zip(aux).enumerate() {
            if settings.patched {
                let cv = gates.get(i).copied().unwrap_or(dc);
                self.trigger.observe(if cv.is_finite() { cv } else { 0. });
            }
            let mut left = HARDWARE_RATE;
            let mut sum = [0.; 2];
            while left > 0. {
                let (tick, width) = held_sample_width(&mut self.remaining, rate, &mut left);
                if tick {
                    self.frame += 1;
                    if self.frame == BLOCK as u32 {
                        self.fill(&settings);
                        self.frame = 0;
                    }
                }
                for (s, v) in sum.iter_mut().zip(self.block[self.frame as usize]) {
                    *s += width * f64::from(v);
                }
            }
            *a = (sum[0] / HARDWARE_RATE) as f32;
            *b = (sum[1] / HARDWARE_RATE) as f32;
        }
    }
}
