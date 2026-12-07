//! Per-channel gain transitions between the two Frames endpoints.

mod poly_lfo;
pub(crate) use poly_lfo::PolyLfo;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const CURVES: &[u8; 4 * 1025 * 2] = include_bytes!("tables/easing.u16le");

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
    let index = 2 * ((curve - 2) * 1025 + (scale >> 6));
    let at = |i| i32::from(u16::from_le_bytes([CURVES[i], CURVES[i + 1]]));
    let a = at(index);
    let b = at(index + 2);
    // The unsigned product on a falling table interval is audible in Bounce.
    // Keep its high bits until the final 16-bit gain conversion.
    let delta = ((b - a) >> 1) as u32;
    let fraction = ((scale & 63) << 10) as u32;
    let shaped = a + (delta.wrapping_mul(fraction) >> 15) as i32;
    let gain_word = |gain: f32| (gain.clamp(0., 1.) * 65535.).round() as i32;
    let from = gain_word(start);
    let to = gain_word(end);
    let gain = from + ((to - from).wrapping_mul(shaped >> 1) >> 15);
    f32::from(gain as u16) / 65535.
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
