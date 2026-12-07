//! Dual Bernoulli gate with a shared 32-bit shift register.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const THRESHOLDS: &[u8; 512] = include_bytes!("tables/thresholds.u16le");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Branches {
    random: u32,
    previous_gate: [u32; 2],
    route_b: [u32; 2],
    active: [u32; 2],
}

impl Unit for Branches {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.random = 1;
        for lane in 0..4 {
            ctx.outs.audio(lane).fill(0.0);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let gates = [ctx.ins.audio(0), ctx.ins.audio(1)];
        let biases = [ctx.ins.audio(2), ctx.ins.audio(3)];
        let toggle = [ctx.ins.control(4) >= 0.5, ctx.ins.control(6) >= 0.5];
        let latch = [ctx.ins.control(5) >= 0.5, ctx.ins.control(7) >= 0.5];

        for sample in 0..ctx.outs.audio(0).len() {
            for channel in 0..2 {
                let high = gates[channel]
                    .get(sample)
                    .copied()
                    .unwrap_or_else(|| ctx.ins.control(channel))
                    > 0.0;
                if high && self.previous_gate[channel] == 0 {
                    let word = (self.random >> (16 * channel)) as u16;
                    let bias = biases[channel]
                        .get(sample)
                        .copied()
                        .unwrap_or_else(|| ctx.ins.control(2 + channel));
                    // The potentiometer runs opposite the ADC code.
                    let adc = ((1.0 - bias.clamp(0.0, 1.0)) * 255.0).round() as usize;
                    let threshold =
                        u16::from_le_bytes([THRESHOLDS[2 * adc], THRESHOLDS[2 * adc + 1]]);
                    let toss = word >= threshold && threshold != u16::MAX;
                    self.route_b[channel] =
                        u32::from(toss ^ (toggle[channel] && self.route_b[channel] != 0));
                    self.active[channel] = 1;
                } else if !high && self.previous_gate[channel] != 0 && !latch[channel] {
                    self.active[channel] = 0;
                }
                self.previous_gate[channel] = u32::from(high);
                ctx.outs.audio(2 * channel)[sample] =
                    f32::from(self.active[channel] != 0 && self.route_b[channel] == 0);
                ctx.outs.audio(2 * channel + 1)[sample] =
                    f32::from(self.active[channel] != 0 && self.route_b[channel] != 0);
            }
            self.random = (self.random >> 1) ^ (0u32.wrapping_sub(self.random & 1) & 0xd0000001);
        }
        DoneAction::Nothing
    }
}
