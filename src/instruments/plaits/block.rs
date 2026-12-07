//! Twelve-sample synthesis blocks on the original Plaits audio clock.

use super::{finite_control, Trigger, HARDWARE_RATE};
use crate::dsp::{held_sample_width, lookup_pitch_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

pub(super) const SIZE: usize = 12;
pub(super) const A0: f32 = 55. / HARDWARE_RATE as f32;

pub(super) fn frequency(note: f32) -> f32 {
    (A0 * 0.25) * lookup_pitch_ratio(note - 9.)
}

#[derive(Clone, Copy)]
pub(super) struct Parameters {
    pub note: f32,
    pub harmonics: f32,
    pub timbre: f32,
    pub morph: f32,
    pub patched: bool,
}

impl Parameters {
    pub(super) fn read(ctx: &ProcessCtx<'_>) -> Self {
        let hz = finite_control(ctx, 0, 220.).clamp(8., 16000.);
        Self {
            note: 69. + 12. * (hz / 440.).log2(),
            harmonics: finite_control(ctx, 1, 0.4).clamp(0., 1.),
            timbre: finite_control(ctx, 2, 0.35).clamp(0., 1.),
            morph: finite_control(ctx, 3, 0.5).clamp(0., 1.),
            patched: ctx.ins.len() >= 9 && ctx.ins.control(6).round() == 1.,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Block {
    remaining: f64,
    trigger: Trigger,
    frame: u32,
    seed: u32,
    peak: [f32; 2],
    lanes: [[f32; SIZE]; 2],
}

impl Block {
    pub(super) fn new() -> Self {
        Self {
            frame: SIZE as u32 - 1,
            seed: 0x21,
            peak: [0.5; 2],
            ..Self::zeroed()
        }
    }

    pub(super) fn resume(&mut self, trigger: Trigger) {
        self.frame = SIZE as u32 - 1;
        self.remaining = 0.;
        self.trigger = trigger;
    }

    pub(super) fn render(
        &mut self,
        ctx: &mut ProcessCtx<'_>,
        patched: bool,
        gains: [f32; 2],
        mut fill: impl FnMut(usize, bool, bool, &mut u32, f32, &mut [[f32; SIZE]; 2], &mut [f32]),
    ) {
        let level = super::level_port(ctx).map(|i| (ctx.ins.audio(i), ctx.ins.control(i)));
        let gates = if patched { ctx.ins.audio(5) } else { &[] };
        let dc = if patched { ctx.ins.control(5) } else { 0. };
        if !patched {
            self.trigger = Trigger::zeroed();
        }
        let Some((main, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        for (i, (a, b)) in main.iter_mut().zip(aux).enumerate() {
            if patched {
                let cv = gates.get(i).copied().unwrap_or(dc);
                self.trigger.observe(if cv.is_finite() { cv } else { 0. });
            }
            let mut left = HARDWARE_RATE;
            let mut sum = [0.; 2];
            while left > 0. {
                let (tick, width) = held_sample_width(
                    &mut self.remaining,
                    ctx.audio.sample_rate.max(1.),
                    &mut left,
                );
                if tick {
                    self.frame += 1;
                    if self.frame == SIZE as u32 {
                        let accent = level.map_or(0.8, |(samples, scalar)| {
                            let cv = samples.get(i).copied().unwrap_or(scalar);
                            if cv.is_finite() {
                                super::compressed_level(cv)
                            } else {
                                0.8
                            }
                        });
                        fill(
                            i,
                            self.trigger.tick(),
                            self.trigger.history & (1 << 20) != 0,
                            &mut self.seed,
                            accent,
                            &mut self.lanes,
                            ctx.aux.f32_mut(),
                        );
                        for ((samples, peak), drive) in
                            self.lanes.iter_mut().zip(&mut self.peak).zip(gains)
                        {
                            if drive < 0. {
                                for sample in samples {
                                    let x = *sample * -drive;
                                    let level = x.abs();
                                    *peak += (level - *peak)
                                        * if level > *peak { 0.05 } else { 0.00002 };
                                    *sample = x * peak.max(1.).recip() * 0.8;
                                }
                            }
                        }
                        self.frame = 0;
                    }
                }
                for (value, lane) in sum.iter_mut().zip(&self.lanes) {
                    *value += width * f64::from(lane[self.frame as usize]);
                }
            }
            *a = (sum[0] / HARDWARE_RATE) as f32;
            *b = (sum[1] / HARDWARE_RATE) as f32;
        }
    }
}

pub(super) fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed as f32 / 4294967296.
}
