//! Plaits' optocoupler envelope and the two output filters.

use super::{Trigger, HARDWARE_RATE};
use crate::dsp::{filter::Filter, semitones_to_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct LowPassGate {
    filters: [Filter; 2],
    mode: u32,
    remaining: u32,
    trigger: Trigger,
    rising: u32,
    modulation: f32,
    state: f32,
    gain: f32,
    gain_step: f32,
    bleed: f32,
}

impl LowPassGate {
    pub(super) fn modulation_state(&self) -> (Trigger, f32) {
        (self.trigger, self.modulation)
    }

    /// Produces the pitch-dependent attack level on each envelope tick.
    fn ping(&mut self, attack: f32, rise: bool) -> f32 {
        if rise {
            self.rising = 1;
        }
        if self.rising == 0 {
            return 0.;
        }
        self.state += attack;
        if self.state < 1. {
            return self.state;
        }
        self.state = 1.;
        self.rising = 0;
        0.
    }

    pub(super) fn process(
        &mut self,
        ctx: &mut ProcessCtx<'_>,
        base: super::block::Parameters,
        model: u32,
        depth: &super::modulation::Depths,
    ) {
        let level_port = super::level_port(ctx);
        let mode = if level_port == Some(16) {
            if base.patched {
                3
            } else {
                2
            }
        } else {
            ctx.ins.control(6).round().clamp(0., 2.) as u32
        };
        if mode != self.mode {
            *self = Self {
                mode,
                ..Self::zeroed()
            };
        }
        if mode == 0 {
            return;
        }

        let rate = ctx.audio.sample_rate as f32;
        let interval = super::control_interval(rate);
        let pitch = super::finite_control(ctx, 0, 220.).clamp(1., 20_000.);
        let attack = 2. * pitch * interval as f32 / rate;
        let decay = super::finite_control(ctx, 7, 0.5).clamp(0., 1.);
        let colour = super::finite_control(ctx, 8, 0.).clamp(0., 1.);
        // The envelope uses nominal 48 kHz; the actual oscillator clock is slightly lower.
        let seconds = interval as f32 / rate * (HARDWARE_RATE as f32 / 48_000.);
        let short_decay = 200. * seconds * semitones_to_ratio(-96. * decay);
        let tail = 20. * seconds * semitones_to_ratio(-72. * decay + 12. * colour) - short_decay;
        let level_input = level_port.map(|p| (ctx.ins.audio(p), ctx.ins.control(p)));
        let input = ctx.ins.audio(5);
        let scalar = ctx.ins.control(5);
        let Some((main, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };

        for (i, (a, b)) in main.iter_mut().zip(aux).enumerate() {
            let cv = input.get(i).copied().unwrap_or(scalar);
            let cv = if cv.is_finite() { cv } else { 0. };
            if base.patched {
                self.trigger.observe(cv);
            }
            if self.remaining == 0 {
                let rise = base.patched && self.trigger.tick();
                if base.patched {
                    depth.advance(&mut self.modulation, rise);
                }
                let level = if let Some((samples, scalar)) = level_input {
                    let level = samples.get(i).copied().unwrap_or(scalar);
                    if level.is_finite() {
                        super::compressed_level(level)
                    } else {
                        0.
                    }
                } else {
                    let attack = if depth.raw[0] == 0. {
                        attack
                    } else {
                        let p = depth.apply(base, model, self.modulation, i);
                        2. * super::block::frequency(p.note)
                            * HARDWARE_RATE as f32
                            * interval as f32
                            / rate
                    };
                    self.ping(attack, rise)
                };
                // The simulated optocoupler opens quickly and closes more slowly near silence.
                let state4 = self.state.powi(4);
                let closed = (1. - self.state).powi(2);
                let coefficient = if level > self.state {
                    0.6
                } else {
                    short_decay + (1. - state4) * tail
                };
                self.state += coefficient * (level - self.state);
                self.gain_step = (self.state - self.gain) / interval as f32;
                self.bleed = (closed + (1. - closed) * colour) * colour * colour;
                let cutoff = ((0.003 + 0.3 * state4 + colour * 0.04) * HARDWARE_RATE as f32 / rate)
                    .min(0.499);
                let x = std::f32::consts::PI * cutoff;
                let g = x * (1. + 0.3736 * x * x);
                for filter in &mut self.filters {
                    filter.configure(g, 0.4);
                }
                self.remaining = interval;
            }
            self.remaining -= 1;
            self.gain += self.gain_step;
            for (sample, filter) in [a, b].into_iter().zip(&mut self.filters) {
                let dry = *sample * self.gain;
                let low = filter.tick(dry).1;
                *sample = low + (dry - low) * self.bleed;
            }
        }
    }
}
