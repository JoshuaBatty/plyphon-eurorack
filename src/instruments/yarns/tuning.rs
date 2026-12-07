//! Adaptive just intonation in 1/128-semitone pitch units.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

use crate::dsp::inlet;

const OCTAVE: i32 = 12 * 128;
const CONSONANCE: &[u8; 1536 * 2] = include_bytes!("tables/consonance.u16le");

fn dissonance(interval: i32) -> i32 {
    let i = interval.rem_euclid(OCTAVE) as usize * 2;
    u16::from_le_bytes([CONSONANCE[i], CONSONANCE[i + 1]]).into()
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Entry {
    pitch: i16,
    note: u8,
    weight: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Tuning {
    history: [Entry; 16],
    held_pitch: [i16; 4],
    held_note: [u8; 4],
    active: [u8; 4],
    cached_pitch: i16,
    cached_note: u8,
    cursor: u8,
}

impl Tuning {
    fn correction(&self, note: i32, low: i32, high: i32, step: usize) -> i32 {
        let mut best = i32::MAX;
        let mut chosen = 0;
        for offset in (low..=high).step_by(step) {
            let mut score = dissonance(offset);
            for entry in self.history {
                score +=
                    dissonance(note + offset - i32::from(entry.pitch)) * i32::from(entry.weight);
                if score > best {
                    break;
                }
            }
            if score < best {
                best = score;
                chosen = offset;
            }
        }
        chosen
    }

    fn note_on(&mut self, note: u8) -> i16 {
        if self.cached_note != note {
            let pitch = i32::from(note) * 128;
            let coarse = self.correction(pitch, -32, 32, 4);
            self.cached_pitch = (pitch + self.correction(pitch, coarse - 6, coarse + 6, 1)) as i16;
            self.cached_note = note;
        }
        for entry in &mut self.history {
            if entry.weight != 255 {
                entry.weight = ((u16::from(entry.weight) * 3) >> 2) as u8;
            }
        }
        self.history[usize::from(self.cursor)] = Entry {
            pitch: self.cached_pitch,
            note,
            weight: 255,
        };
        self.cursor = (self.cursor + 1) % 16;
        self.cached_pitch.clamp(0, 16383)
    }

    fn note_off(&mut self, note: u8) {
        for entry in &mut self.history {
            if entry.note == note && entry.weight == 255 {
                entry.weight = 192;
            }
        }
    }
}

impl Unit for Tuning {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.cached_note = 255;
        self.held_note.fill(255);
        for lane in 0..4 {
            ctx.outs.audio(lane).fill(ctx.ins.control(lane));
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.control(8) <= 0. {
            if self.cached_note != 255 {
                *self = Self::zeroed();
                self.cached_note = 255;
                self.held_note.fill(255);
            }
            for lane in 0..4 {
                let input = ctx.ins.audio(lane);
                let output = ctx.outs.audio(lane);
                if input.len() == output.len() {
                    output.copy_from_slice(input);
                } else {
                    output.fill(ctx.ins.control(lane));
                }
            }
            return DoneAction::Nothing;
        }
        for i in 0..ctx.outs.audio(0).len() {
            for lane in 0..4 {
                let input = inlet(ctx, lane, i);
                let note = input.round().clamp(0., 127.) as u8;
                let gate = inlet(ctx, lane + 4, i) > 0.;
                let changed = self.held_note[lane] != note;
                if self.active[lane] != 0 && (!gate || changed) {
                    self.note_off(self.held_note[lane]);
                }
                if gate && (self.active[lane] == 0 || changed) {
                    self.held_pitch[lane] = self.note_on(note);
                    self.held_note[lane] = note;
                }
                self.active[lane] = gate.into();
                ctx.outs.audio(lane)[i] = if self.held_note[lane] == note {
                    f32::from(self.held_pitch[lane]) / 128.
                } else {
                    input
                };
            }
        }
        DoneAction::Nothing
    }
}
