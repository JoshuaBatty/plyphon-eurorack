//! Filtered mallet, plectrum and particle strikes for the Elements modal patch.

pub(crate) mod body;
mod ominous;
mod particles;
mod sources;
mod strings;

use crate::dsp::{filter::Filter, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Strike {
    until_control_tick: f64,
    particles: particles::Particles,
    filter: Filter,
    damping: f32,
    remaining: u32,
    model: u32,
    high: u32,
    mute: f32,
}

impl Strike {
    fn write_outputs(
        &mut self,
        ctx: &mut ProcessCtx<'_>,
        i: usize,
        impulse: f32,
        drive: f32,
        bleed: f32,
    ) {
        let hit = self.filter.tick(impulse).1;
        ctx.outs.audio(0)[i] = hit * drive * 0.5;
        ctx.outs.audio(1)[i] = self.mute * drive * 0.125;
        ctx.outs.audio(2)[i] = hit * bleed;
    }
}

impl Unit for Strike {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for ch in 0..3 {
            ctx.outs.audio(ch).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = ctx.ins.control(1) as u32;
        if model != self.model {
            *self = Self {
                model,
                particles: self.particles,
                ..Self::zeroed()
            };
        }
        if model == 0 {
            return self.init(ctx);
        }
        let knob = |port| {
            let v = ctx.ins.control(port);
            if v.is_finite() {
                v.clamp(0., 1.)
            } else {
                0.
            }
        };
        let shape = knob(2);
        let index = f64::from((knob(3) * 256.) as u32);
        let signature = knob(4);
        let level = 1.25 * knob(5);
        let drive = level.min(1.) * 1.5;
        let bleed = (level - 1.).max(0.) * 2.;
        let rate = ctx.audio.sample_rate.max(1.);
        let relative_rate = rate / 32000.;
        // Evaluate the original 257 timbre knots. Preserve the impulse area
        // when the host runs the strike filter above or below its native rate.
        let f = (0.001 * 10_f64.powf(2.7 * index / 256.)).min(0.499);
        let pulse = ((0.42 / f) * 4_f64.powf(f * f) * relative_rate) as f32;
        let cutoff = (f / relative_rate).min(0.499);
        self.filter
            .configure((std::f64::consts::PI * cutoff).tan() as f32, 0.5);
        let separation = (4096. * shape * shape) as u32 + 63;
        for i in 0..ctx.outs.audio(0).len() {
            let high = inlet(ctx, 0, i) > 0.;
            let rising = high && self.high == 0;
            self.high = u32::from(high);
            if model == 3 {
                let impulse = self.particles.tick(high, rising, shape, pulse, rate);
                self.write_outputs(ctx, i, impulse, drive, bleed);
                continue;
            }
            let mut impulse = 0.;
            if rising {
                if model == 1 {
                    impulse = pulse;
                    self.damping = 0.;
                    self.mute = 0.;
                } else {
                    impulse = -pulse * (0.05 + signature * 0.2);
                    self.remaining =
                        ((f64::from(separation) * relative_rate).round() as u32).saturating_add(1);
                }
            }
            // The original voice takes one damping value for 16 samples.
            // Advance that envelope independently of Plyphon's callback size.
            while self.until_control_tick <= 0. {
                if model == 1 {
                    if !high {
                        self.damping = 1. - 0.95 * (1. - self.damping);
                    }
                    self.mute = self.damping * (1. - shape);
                } else {
                    let held = (f64::from(self.remaining) / relative_rate).round() as u32;
                    for j in 0..16 {
                        if j < held {
                            self.damping = 1. - 0.997 * (1. - self.damping);
                        } else {
                            self.damping *= 0.9;
                        }
                    }
                    self.mute = self.damping * 0.5;
                }
                self.until_control_tick += rate;
            }
            self.until_control_tick -= 2000.;
            if self.remaining > 0 {
                self.remaining -= 1;
                if self.remaining == 0 {
                    impulse = pulse;
                }
            }
            self.write_outputs(ctx, i, impulse, drive, bleed);
        }
        DoneAction::Nothing
    }
}
