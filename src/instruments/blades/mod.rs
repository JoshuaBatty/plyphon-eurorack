//! One morphing Blades filter and its drive circuit.

use crate::dsp::{filter::Filter, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Cell {
    filter: Filter,
    feedback: f32,
    previous_input: f32,
    noise: u32,
}

fn fold(x: f32) -> f32 {
    1.0 - ((x + 1.0).rem_euclid(4.0) - 2.0).abs()
}

impl Unit for Cell {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.noise = 1;
        ctx.outs.audio(0).fill(0.0);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let rate = ctx.audio.sample_rate as f32;
        for i in 0..ctx.outs.audio(0).len() {
            let signal = inlet(ctx, 0, i);
            let hz = inlet(ctx, 1, i).clamp(1.0, rate * 0.45);
            let resonance = inlet(ctx, 2, i).clamp(0.0, 1.0);
            let mode = 2.0 * inlet(ctx, 3, i).clamp(0.0, 1.0);
            let gain = inlet(ctx, 4, i).clamp(0.0, 10.0);
            let shape = inlet(ctx, 5, i).clamp(0.0, 1.0);
            let g = (std::f32::consts::PI * hz / (rate * 2.0)).tan();
            self.filter.configure(g, 0.7);
            let mut output = 0.0;
            for x in [(signal + self.previous_input) * 0.5, signal] {
                let driven = x * gain;
                let clipped = driven.tanh();
                let folded = fold(fold(driven) * 1.5) / 1.5;
                self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (self.noise as i32 as f32) * (1e-8 / i32::MAX as f32);
                let input = clipped
                    + shape * (folded - clipped)
                    + noise
                    + 1.85 * resonance * self.feedback.tanh();
                let (bp, lp) = self.filter.tick(input);
                self.feedback = bp;
                let hp = input - bp / 0.7 - lp;
                output += if mode <= 1.0 {
                    lp + mode * (bp - lp)
                } else {
                    bp + (mode - 1.0) * (hp - bp)
                };
            }
            self.previous_input = signal;
            ctx.outs.audio(0)[i] = output * 0.5;
        }
        DoneAction::Nothing
    }
}
