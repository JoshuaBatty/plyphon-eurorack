//! Sixteen-value loop from the Marbles random sequence engine. Below the
//! midpoint the mutation control replaces values. Above it the read head
//! jumps to another step. Exactly at the midpoint the loop repeats in order.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Sequence {
    values: [f32; 16],
    write: u32,
    step: u32,
    seed: u32,
    last_gate: f32,
    held: f32,
}

impl Sequence {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
}

impl Unit for Sequence {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.seed = ctx.ins.control(3) as u32;
        for i in 0..16 {
            self.values[i] = self.random();
        }
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let gates = ctx.ins.audio(0);
        let gate_dc = ctx.ins.control(0);
        let memory = ctx.ins.control(1).clamp(0., 1.);
        let length = (ctx.ins.control(2) as u32).clamp(1, 16);
        let probability = (2. * memory - 1.).powi(2);
        for (i, out) in ctx.outs.audio(0).iter_mut().enumerate() {
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            if gate > 0. && self.last_gate <= 0. {
                let mutate = self.random() < probability;
                if mutate && memory <= 0.5 {
                    self.values[self.write as usize] = self.random();
                    self.write = (self.write + 1) % 16;
                    self.step = length - 1;
                } else if mutate {
                    self.step = (self.random() * length as f32) as u32;
                } else {
                    self.step = (self.step + 1) % length;
                }
                let index = (self.write + 16 - length + self.step) % 16;
                self.held = self.values[index as usize];
            }
            self.last_gate = gate;
            *out = self.held;
        }
        DoneAction::Nothing
    }
}
