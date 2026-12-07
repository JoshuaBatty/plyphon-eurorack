//! Sixty-four note, rest or tie steps, with a slide bit in each velocity byte.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{buffer_at, ProcessCtx};

pub(super) const REST: u8 = 128;
pub(super) const TIE: u8 = 129;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Step {
    pub(super) key: u8,
    pub(super) velocity: u8,
}

impl Step {
    pub(super) fn slid(self) -> bool {
        self.velocity & 128 != 0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Phrase {
    pub(super) steps: [Step; 64],
    pub(super) len: u8,
}

impl Phrase {
    pub(super) fn from_slot(ctx: &ProcessCtx<'_>, slot: f32) -> Option<Self> {
        if !slot.is_finite() || slot < 0. || slot.fract() != 0. {
            return None;
        }
        let b = buffer_at(ctx.buffers, &ctx.local_bufs, slot as usize)?;
        if b.num_channels() != 2 || !(1..=64).contains(&b.num_frames()) {
            return None;
        }
        let mut phrase = Self::zeroed();
        for &[key, velocity] in b.data().as_chunks::<2>().0 {
            if !(0.0..=129.).contains(&key)
                || !(0.0..=255.).contains(&velocity)
                || key.fract() != 0.
                || velocity.fract() != 0.
            {
                return None;
            }
            phrase.steps[usize::from(phrase.len)] = Step {
                key: key as u8,
                velocity: velocity as u8,
            };
            phrase.len += 1;
        }
        Some(phrase)
    }

    pub(super) fn root(&self) -> u8 {
        self.steps[..usize::from(self.len)]
            .iter()
            .find(|step| step.key < REST)
            .map_or(60, |step| step.key)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Recorder {
    pub(super) phrase: Phrase,
    pub(super) mode: u8,
    cursor: u8,
    wrap_at: u8,
}

impl Recorder {
    pub(super) fn set_mode(&mut self, mode: u8) {
        if mode != self.mode {
            self.mode = mode;
            self.cursor = 0;
            if mode == 2 && self.phrase.len != 0 {
                self.wrap_at = self.phrase.len;
            } else if mode != 0 {
                self.phrase = Phrase::zeroed();
                self.wrap_at = 64;
            }
        }
    }

    pub(super) fn enter(&mut self, key: u8, velocity: u8) {
        if self.mode != 0 {
            let step = &mut self.phrase.steps[usize::from(self.cursor)];
            step.key = key;
            step.velocity |= velocity;
            self.cursor += 1;
            self.phrase.len = self.phrase.len.max(self.cursor);
            self.cursor %= self.wrap_at;
        }
    }
}
