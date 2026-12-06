//! A group of up to six ramp, hold and step segments, with a gated loop.
//! Ramp and hold segments advance by elapsed time. A step waits for a new edge.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Segments {
    active: u32,
    index: u32,
    phase: f32,
    start: f32,
    value: f32,
    gate: f32,
}

impl Segments {
    fn advance(
        &mut self,
        count: usize,
        loop_start: usize,
        loop_end: usize,
        gate: bool,
        step: bool,
    ) {
        let next = self.index as usize + 1;
        let looping = loop_start != 0
            && loop_start <= loop_end
            && next == loop_end
            && (gate || loop_end == count || step);
        if !looping && next >= count {
            self.active = 0;
            return;
        }
        self.index = if looping { loop_start - 1 } else { next } as u32;
        self.phase = 0.;
        self.start = self.value;
    }
}

impl Unit for Segments {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for lane in 0..2 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let count = (ctx.ins.control(1) as usize).clamp(1, 6);
        let loop_start = (ctx.ins.control(2) as usize).min(count);
        let loop_end = (ctx.ins.control(3) as usize).min(count);
        let kinds: [usize; 6] =
            std::array::from_fn(|i| (ctx.ins.control(4 + 3 * i) as usize).min(2));
        let levels: [f32; 6] = std::array::from_fn(|i| ctx.ins.control(5 + 3 * i).clamp(0., 1.));
        let increments: [f32; 6] = std::array::from_fn(|i| {
            (ctx.audio.sample_rate as f32 * ctx.ins.control(6 + 3 * i).clamp(0.001, 30.)).recip()
        });
        let gates = ctx.ins.audio(0);
        let gate_dc = ctx.ins.control(0);
        let Some((signal, stage)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        self.index = self.index.min(count as u32 - 1);
        for i in 0..signal.len() {
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            let edge = gate > 0. && self.gate <= 0.;
            self.gate = gate;
            if edge {
                if self.active != 0 && kinds[self.index as usize] == 2 {
                    self.advance(count, loop_start, loop_end, true, true);
                } else {
                    self.index = 0;
                    self.active = 1;
                    self.phase = 0.;
                    self.start = self.value;
                }
            }
            if self.active != 0 {
                let index = self.index as usize;
                let kind = kinds[index];
                let mut target = levels[index];
                if kind == 0 {
                    target = if index + 1 == count {
                        0.
                    } else if kinds[index + 1] != 0 {
                        levels[index + 1]
                    } else if index == 0 {
                        1.
                    } else {
                        target
                    };
                }
                self.phase = (self.phase + increments[index]).min(1.);
                self.value = if kind == 1 {
                    target
                } else {
                    self.start + self.phase * (target - self.start)
                };
                stage[i] = (index + 1) as f32;
                if self.phase >= 1. && kind != 2 {
                    self.advance(count, loop_start, loop_end, gate > 0., false);
                }
            } else {
                stage[i] = 0.;
            }
            signal[i] = self.value;
        }
        DoneAction::Nothing
    }
}
