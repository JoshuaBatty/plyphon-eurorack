//! Marbles' sixteen-step déjà vu loop and clock generator.

mod clock;
mod ramp_extractor;
pub(crate) use clock::TGenerator;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const WORD_RANGE: f32 = 4294967296.0;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct RandomLoop {
    values: [f32; 16],
    write: u32,
    step: u32,
    seed: u32,
}

impl RandomLoop {
    fn random<const FIRMWARE: bool>(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        if FIRMWARE {
            self.seed as f32 / WORD_RANGE
        } else {
            (self.seed >> 8) as f32 / 16777216.0
        }
    }

    fn init<const FIRMWARE: bool>(&mut self, seed: u32) {
        self.seed = seed;
        for i in 0..16 {
            self.values[i] = self.random::<FIRMWARE>();
        }
    }

    fn next<const FIRMWARE: bool>(&mut self, memory: f32, length: u32) -> f32 {
        let probability = (2.0 * memory - 1.0).powi(2);
        let mutate = self.random::<FIRMWARE>() < probability;
        if mutate && memory <= 0.5 {
            self.values[self.write as usize] = self.random::<FIRMWARE>();
            self.write = (self.write + 1) % 16;
            self.step = length - 1;
        } else if mutate {
            self.step = (self.random::<FIRMWARE>() * length as f32) as u32;
        } else {
            self.step = (self.step + 1) % length;
        }
        let index = (self.write + 16 - length + self.step) % 16;
        let value = self.values[index as usize];
        if FIRMWARE {
            value.fract()
        } else {
            value
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Sequence {
    sequence: RandomLoop,
    last_gate: f32,
    held: f32,
}

impl Unit for Sequence {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.sequence.init::<false>(ctx.ins.control(3) as u32);
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let gates = ctx.ins.audio(0);
        let gate_dc = ctx.ins.control(0);
        let memory = ctx.ins.control(1).clamp(0., 1.);
        let length = (ctx.ins.control(2) as u32).clamp(1, 16);
        for (i, out) in ctx.outs.audio(0).iter_mut().enumerate() {
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            if gate > 0. && self.last_gate <= 0. {
                self.held = self.sequence.next::<false>(memory, length);
            }
            self.last_gate = gate;
            *out = self.held;
        }
        DoneAction::Nothing
    }
}
