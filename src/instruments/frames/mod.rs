//! Per-channel gain transitions over Frames keyframes.

mod keyframes;
mod poly_lfo;
pub(crate) mod sequence;
pub(crate) use poly_lfo::PolyLfo;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const CURVES: &[u8; 4 * 1025 * 2] = include_bytes!("tables/easing.u16le");

fn word(value: f32) -> u16 {
    (value.clamp(0., 1.) * 65535.).round() as u16
}

fn eased_word(from: u16, to: u16, scale: usize, curve: usize) -> u16 {
    let shaped = match curve {
        0 => {
            if scale < 32768 {
                0
            } else {
                65535
            }
        }
        1 => scale as i32,
        _ => table_scale(scale, curve),
    };
    let from = i32::from(from);
    (from + ((i32::from(to) - from).wrapping_mul(shaped >> 1) >> 15)) as u16
}

fn table_scale(scale: usize, curve: usize) -> i32 {
    let index = 2 * ((curve - 2) * 1025 + (scale >> 6));
    let at = |i| i32::from(u16::from_le_bytes([CURVES[i], CURVES[i + 1]]));
    let a = at(index);
    // Falling intervals use the original unsigned multiply, including its wrap.
    let delta = ((at(index + 2) - a) >> 1) as u32;
    let fraction = ((scale & 63) << 10) as u32;
    a + (delta.wrapping_mul(fraction) >> 15) as i32
}

fn curved_gain(frame: f32, start: f32, end: f32, curve: usize) -> f32 {
    if frame <= 0. || start == end {
        return start;
    }
    if frame >= 1. {
        return end;
    }
    if curve == 0 {
        return if frame < 0.5 { start } else { end };
    }

    let scale = (frame * 65536.) as usize;
    f32::from(eased_word(word(start), word(end), scale, curve)) / 65535.
}

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Curves;

impl Unit for Curves {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.process(ctx)
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let frame = ctx.ins.control(0);
        if let Some(gains) = keyframes::buffer_gains(ctx, frame) {
            for (lane, value) in gains.into_iter().enumerate() {
                *ctx.outs.control(lane) = value;
            }
            return DoneAction::Nothing;
        }
        for lane in 0..4 {
            let curve = (ctx.ins.control(9 + lane) as usize).min(5);
            *ctx.outs.control(lane) = if curve == 1 {
                ctx.ins.control(13 + lane)
            } else {
                curved_gain(
                    frame,
                    ctx.ins.control(1 + lane),
                    ctx.ins.control(5 + lane),
                    curve,
                )
            };
        }
        DoneAction::Nothing
    }
}
