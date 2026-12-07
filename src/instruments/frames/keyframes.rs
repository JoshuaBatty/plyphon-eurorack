//! Read a host-editable sequence of up to 64 four-channel keyframes.

use super::{eased_word, word};
use plyphon_unit::unit::{buffer_at, ProcessCtx};

pub(super) fn rows<'a>(ctx: &'a ProcessCtx<'_>, slot: f32) -> Option<&'a [[f32; 5]]> {
    if !slot.is_finite() || slot < 0. || slot.fract() != 0. {
        return None;
    }
    let buffer = buffer_at(ctx.buffers, &ctx.local_bufs, slot as usize)?;
    if buffer.num_channels() != 5 || !(1..=64).contains(&buffer.num_frames()) {
        return None;
    }
    let rows = buffer.data().as_chunks::<5>().0;
    if rows.iter().flatten().any(|v| !(0.0..=1.0).contains(v))
        || rows.windows(2).any(|r| word(r[0][0]) >= word(r[1][0]))
    {
        return None;
    }

    Some(rows)
}

pub(super) fn buffer_gains(ctx: &ProcessCtx<'_>, frame: f32) -> Option<[f32; 4]> {
    // Previously compiled graphs end at input 16.
    if ctx.ins.len() < 18 {
        return None;
    }
    let rows = rows(ctx, ctx.ins.control(17))?;
    let time = word(frame);
    let right = rows.partition_point(|r| word(r[0]) < time);
    let b = &rows[right.min(rows.len() - 1)];
    if right == 0 || right == rows.len() || word(b[0]) == time {
        return Some(std::array::from_fn(|i| f32::from(word(b[1 + i])) / 65535.));
    }
    let a = &rows[right - 1];
    let start = word(a[0]);
    let scale = (u32::from(time - start) << 16) / u32::from(word(b[0]) - start);
    Some(std::array::from_fn(|i| {
        let curve = (ctx.ins.control(9 + i) as usize).min(5);
        let gain = eased_word(word(a[1 + i]), word(b[1 + i]), scale as usize, curve);
        f32::from(gain) / 65535.
    }))
}
