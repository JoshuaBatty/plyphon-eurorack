//! Four integrator filter with nonlinear resonance feedback and an AC-coupled VCA.
//! The original output taps follow the Ripples model by Tyler Coy.

use crate::dsp::inlet;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Ripples {
    stages: [f32; 4],
    previous_input: f32,
    vca_dc: f32,
    noise: u32,
}

impl Unit for Ripples {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.noise = 1;
        for port in 0..7 {
            ctx.outs.audio(port).fill(0.0);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let rate = ctx.audio.sample_rate as f32;
        let dc = 1.0 - (-std::f32::consts::TAU * 0.34 / rate).exp();
        for i in 0..ctx.outs.audio(0).len() {
            let signal = inlet(ctx, 0, i);
            let hz = inlet(ctx, 1, i).clamp(1.0, rate * 0.45);
            let resonance = inlet(ctx, 2, i).clamp(0.0, 1.3);
            let level = inlet(ctx, 3, i).max(0.0);
            let four_pole = inlet(ctx, 4, i) >= 0.5;
            let g = (std::f32::consts::PI * hz / (rate * 2.0)).tan();
            let a = g / (1.0 + g);
            let feedback = 5.2 * resonance;
            let mut taps = [0.0; 4];
            let mut core_input = 0.0;
            for x in [(signal + self.previous_input) * 0.5, signal] {
                self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = self.noise as i32 as f32 * (1e-8 / i32::MAX as f32);
                // Solve the feedback loop at the current sample. The OTA limits its amplitude.
                let b = 1.0 - a;
                let [s0, s1, s2, s3] = self.stages;
                let free = b * (s3 + a * (s2 + a * (s1 + a * s0)));
                let g4 = a * a * a * a;
                let mut last = (free + g4 * x) / (1.0 + g4 * feedback);
                for _ in 0..2 {
                    let t = (2.0 * last).tanh();
                    let error = last - free - g4 * (x - 0.5 * feedback * t);
                    last -= error / (1.0 + g4 * feedback * (1.0 - t * t));
                }
                core_input = x - 0.5 * feedback * (2.0 * last).tanh() + noise;
                let mut stage_input = core_input;
                for (tap, state) in taps.iter_mut().zip(&mut self.stages) {
                    let delta = a * (stage_input - *state);
                    *tap = *state + delta;
                    *state = *tap + delta;
                    stage_input = *tap;
                }
            }
            self.previous_input = signal;
            let [p1, p2, p3, p4] = taps;
            let bp2 = (p1 - p2) * 2.0;
            let bp4 = (p2 - 2.0 * p3 + p4) * 4.0;
            let hp = core_input - 2.0 * p1 + p2;
            let selected = if four_pole { p4 } else { p2 };
            self.vca_dc += dc * (selected - self.vca_dc);
            let gain = if level <= 1.0 {
                level
            } else {
                1.0 + 0.5 * (2.0 * (level - 1.0)).tanh()
            };
            let vca = (selected - self.vca_dc) * gain;
            for (port, value) in [bp2, p2, p4, vca, hp, bp4, selected]
                .into_iter()
                .enumerate()
            {
                ctx.outs.audio(port)[i] = value;
            }
        }
        DoneAction::Nothing
    }
}
