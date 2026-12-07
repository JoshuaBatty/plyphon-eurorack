//! Dispersive string and its cross-fed stereo reverb at the original 48 kHz.

use super::{dc_block, dirty_cutoff, noise, reverb::Reverb, StringSettings, StringVoice};
use crate::dsp::{held_sample_width, limit_pickups, lookup_pitch_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct StringReverb {
    remaining: f64,
    input_area: f64,
    reverb: Reverb,
    held: [f32; 2],
    pluck_rng: u32,
    tick: u32,
    gate: u32,
    trigger: u32,
    strike_cutoff: f32,
}

pub(super) fn string_mix(
    room: &mut Reverb,
    memory: &mut [i16],
    [a, b]: [f32; 2],
    position: f32,
    brightness: f32,
    damping: f32,
) -> [f32; 2] {
    let left = a * position + (1. - position) * b;
    let right = b * position + (1. - position) * a;
    let wet = room.tick(
        crate::dsp::reverb::Model::Rings,
        memory,
        (left + right) * 0.2,
        0.35 + 0.63 * damping,
        0.3 + brightness * 0.6,
    );
    let mix = 0.1 + damping * 0.5;
    [
        left + (wet[0] - left) * mix,
        -(right + (wet[1] - right) * mix),
    ]
}

impl StringReverb {
    pub(super) fn reset(&mut self, string: &mut StringVoice, ctx: &mut ProcessCtx<'_>) {
        *self = Self::zeroed();
        self.reverb.reset(48000.);
        string.reset(48000.);
        ctx.aux.f32_mut().fill(0.);
    }

    fn sample(
        &mut self,
        string: &mut StringVoice,
        memory: &mut [i16],
        x: f32,
        settings: [f32; 5],
        internal: bool,
    ) -> [f32; 2] {
        let [frequency, structure, brightness, damping, position] = settings;
        let normalized = frequency / 48000.;
        if self.tick == 0 {
            let bright = brightness * (2. - brightness);
            self.strike_cutoff = (normalized * lookup_pitch_ratio((bright - 0.5) * 96.)).min(0.499);
            let dispersion = if structure < 0.24 {
                (structure - 0.24) * 4.166
            } else {
                (structure - 0.26).max(0.) * 1.35135
            };
            string.dispersion.noise_filter = lookup_pitch_ratio((brightness - 1.) * 48.);
            string.dispersion.bridge_pole = 1. - 20. / 48000.;
            let external = 0.4 * lookup_pitch_ratio((bright - 1.) * 108.);
            string.exciter.configure(
                dirty_cutoff(if internal {
                    self.strike_cutoff
                } else {
                    external
                }),
                if internal { 1.5 } else { 0.8 },
            );
            string.loop_state.configure(
                48000.,
                StringSettings {
                    frequency: normalized,
                    brightness,
                    damping: damping * (2. - damping),
                    position,
                    dispersion,
                },
                24,
                |octaves| lookup_pitch_ratio(octaves * 12.),
            );
        }
        if self.trigger != 0 && internal {
            string
                .plucker
                .trigger(normalized, self.strike_cutoff, position);
        }
        // The plucker consumes its random samples before dispersion for each 24-sample block.
        if internal && (self.tick == 0 || self.trigger != 0) {
            self.pluck_rng = string.seed;
            for _ in 0..string.plucker.remaining.min(24 - self.tick) {
                noise(&mut string.seed);
            }
        }
        self.trigger = 0;
        self.tick = (self.tick + 1) % 24;
        let external = string.exciter.tick(x * std::f32::consts::FRAC_1_SQRT_2).1;
        let pluck = if internal {
            string.plucker.tick(&mut self.pluck_rng)
        } else {
            0.
        };
        let input = dc_block(external + pluck, &mut string.input_dc, 1. - 10. / 48000.);
        let pair = string_mix(
            &mut self.reverb,
            memory,
            string.pickups(input),
            position,
            brightness,
            damping,
        );
        limit_pickups(pair, &mut string.peak, 1.4)
    }

    pub(super) fn render(&mut self, string: &mut StringVoice, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate;
        let settings = std::array::from_fn(|i| {
            let value = ctx.ins.control(i + 2);
            let value = if value.is_finite() {
                value
            } else {
                [220., 0.25, 0.5, 0.3, 0.25][i]
            };
            if i == 0 {
                value.clamp(8., 16000.)
            } else {
                value.clamp(0., 1.)
            }
        });
        let internal = ctx.ins.control(8) >= 0.5;
        let gate = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let audio = ctx.ins.audio(0);
        let audio_dc = ctx.ins.control(0);
        let memory = ctx.aux.cast_mut::<i16>();
        let Some((main, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        if memory.len() < super::reverb::MEMORY {
            main.fill(0.);
            aux.fill(0.);
            return;
        }
        for (i, (l, r)) in main.iter_mut().zip(aux).enumerate() {
            let high = u32::from(gate.get(i).copied().unwrap_or(gate_dc) > 0.);
            if high > self.gate {
                self.trigger = 1;
            }
            self.gate = high;
            let x = audio.get(i).copied().unwrap_or(audio_dc);
            let x = if x.is_finite() { f64::from(x) } else { 0. };
            let mut left = 48000.;
            let mut sum = [0_f64; 2];
            while left > 0. {
                let (tick, width) = held_sample_width(&mut self.remaining, rate, &mut left);
                self.input_area += x * width / rate;
                if tick {
                    self.held =
                        self.sample(string, memory, self.input_area as f32, settings, internal);
                    self.input_area = 0.;
                }
                for (s, v) in sum.iter_mut().zip(self.held) {
                    *s += f64::from(v) * width;
                }
            }
            [*l, *r] = sum.map(|s| (s / 48000.) as f32);
        }
    }
}
