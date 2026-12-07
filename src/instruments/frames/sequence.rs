//! Triggered keyframes, frame-boundary pulses, and the per-lane VCA response.
use super::{keyframes, word};
use crate::dsp::inlet;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const LINEAR: &[u8] = include_bytes!("tables/vca-linear.u16le");
const BALANCE: &[u8] = include_bytes!("tables/response-balance.u16le");

fn table(data: &[u8], index: usize) -> i32 {
    i32::from(u16::from_le_bytes([data[2 * index], data[2 * index + 1]]))
}

fn dac_code(gain: u16, response: f32) -> i32 {
    let index = usize::from(gain >> 6);
    let a = table(LINEAR, index);
    let fraction = (i32::from(gain) & 63) << 10;
    let linear = a + (((table(LINEAR, index + 1) - a) * fraction) >> 16);
    let blend = table(BALANCE, (response.clamp(0., 1.) * 255.).round() as usize);
    (linear + (((65535 - i32::from(gain) - linear) * blend) >> 15)) >> 4
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Sequence {
    step: u32,
    armed: u32,
    previous_position: u32,
    previous_nearest: u32,
    can_fire: u32,
    pulse: u32,
    codes: [i32; 4],
    amplitudes: [f32; 4],
}

impl Sequence {
    fn boundary(&mut self, rows: &[[u16; 5]], time: u16, position: usize, duration: u32) {
        let before = if position > 0 {
            rows[position - 1][0]
        } else {
            0
        };
        let nearest = if rows
            .get(position)
            .is_some_and(|r| r[0] - time < time - before)
        {
            position + 1
        } else {
            position
        };
        if self.previous_position != position as u32 {
            self.previous_position = position as u32;
            if self.can_fire != 0 {
                self.pulse = duration;
                self.can_fire = 0;
            }
        }
        if self.previous_nearest != nearest as u32 {
            self.previous_nearest = nearest as u32;
            self.can_fire = 1;
        }
    }

    fn amplitude(&mut self, lane: usize, gain: f32, response: f32) -> f32 {
        if response < 0. {
            return gain;
        }
        let code = dac_code(word(gain), response);
        if self.codes[lane] != code {
            self.codes[lane] = code;
            // The 12-bit command spans 2.5 V on the original 2164 response curve.
            self.amplitudes[lane] = 10_f32.powf(-3.75 * code as f32 / 4096.);
        }
        self.amplitudes[lane]
    }
}

impl Unit for Sequence {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.previous_position = u32::MAX;
        self.previous_nearest = u32::MAX;
        self.codes = [-1; 4];
        for i in 0..5 {
            ctx.outs.audio(i).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(1) as u32;
        let emit = ctx.ins.control(4) > 0.;
        let response: [f32; 4] = std::array::from_fn(|i| ctx.ins.control(17 + i));
        if mode != 2 && !emit && response.iter().all(|&v| v < 0.) {
            self.pulse = 0;
            for i in 0..5 {
                ctx.outs.audio(i).fill(0.);
            }
            return DoneAction::Nothing;
        }
        let mut rows = [[0; 5]; 64];
        let count = if mode == 2 || (emit && mode == 0) {
            if let Some(data) = keyframes::rows(ctx, ctx.ins.control(3)) {
                for (dst, src) in rows.iter_mut().zip(data) {
                    *dst = src.map(word);
                }
                data.len()
            } else {
                rows[1][0] = u16::MAX;
                for lane in 0..4 {
                    rows[0][lane + 1] = word(ctx.ins.control(5 + lane));
                    rows[1][lane + 1] = word(ctx.ins.control(9 + lane));
                }
                2
            }
        } else {
            0
        };
        let rows = &rows[..count];
        let duration = (ctx.audio.sample_rate * 127. * 562. / 72_000_000.)
            .ceil()
            .max(1.) as u32;
        let frame = word(ctx.ins.control(2));
        if emit && mode == 0 {
            let position = rows.partition_point(|r| r[0] < frame);
            self.boundary(rows, frame, position, duration);
        }
        if self.step as usize >= count {
            self.step = 0;
        }
        for i in 0..ctx.outs.audio(0).len() {
            if mode == 2 {
                let clock = inlet(ctx, 0, i);
                if clock < 1. / 3. {
                    self.armed = 1;
                }
                if clock > 2. / 3. && self.armed != 0 {
                    self.armed = 0;
                    self.step = (self.step + 1) % count as u32;
                }
                if emit {
                    let index = self.step as usize;
                    self.boundary(rows, rows[index][0], index, duration);
                }
            }
            for (lane, curve) in response.iter().copied().enumerate() {
                let gain = if mode == 2 {
                    f32::from(rows[self.step as usize][lane + 1]) / 65535.
                } else {
                    inlet(ctx, 13 + lane, i)
                };
                ctx.outs.audio(lane)[i] = self.amplitude(lane, gain, curve);
            }
            ctx.outs.audio(4)[i] = f32::from(emit && mode != 1 && self.pulse != 0);
            self.pulse = self.pulse.saturating_sub(1);
        }
        DoneAction::Nothing
    }
}
