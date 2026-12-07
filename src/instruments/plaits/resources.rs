//! Snapshot of an optional host buffer containing one engine's 4 KiB sound data.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{io::buffer_at, ProcessCtx};

pub(super) const SIZE: usize = 4096;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Resource {
    bytes: [u8; SIZE],
    buffer: i32,
    revision: f32,
    model: u32,
    valid: u32,
}
impl Resource {
    /// A new buffer number, revision or engine reloads the complete region.
    pub(super) fn update(&mut self, ctx: &ProcessCtx<'_>, model: u32) -> bool {
        let requested = ctx.ins.len() >= 16 && matches!(model, 4 | 18..=21);
        let id = if requested { ctx.ins.control(14) } else { -1. };
        let id = if id.is_finite() && id >= 0. && id.fract() == 0. {
            id as i32
        } else {
            -1
        };
        let revision = if requested {
            super::finite_control(ctx, 15, 0.)
        } else {
            0.
        };
        if self.model == model && self.buffer == id && self.revision == revision {
            return false;
        }
        let old = self.valid != 0;
        self.buffer = id;
        self.revision = revision;
        self.model = model;
        self.valid = 0;
        if id < 0 {
            return old;
        }
        let Some(buffer) = buffer_at(ctx.buffers, &ctx.local_bufs, id as usize) else {
            return old;
        };
        if buffer.num_frames() != SIZE || buffer.num_channels() != 1 {
            return old;
        }
        for (dest, &x) in self.bytes.iter_mut().zip(buffer.data()) {
            if !(0. ..=255.).contains(&x) || x.fract() != 0. {
                return old;
            }
            *dest = x as u8;
        }
        // The 64 wave selectors can address 192 factory waves or 15 packed custom waves.
        if model == 4 && self.bytes[..64].iter().any(|&id| id >= 207) {
            return old;
        }
        self.valid = 1;
        true
    }
    pub(super) fn bytes(&self) -> Option<&[u8; SIZE]> {
        (self.valid != 0).then_some(&self.bytes)
    }
}
