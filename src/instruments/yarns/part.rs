//! Clocked note generation for four host note and gate inputs.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

use super::phrase::{Phrase, Recorder, REST, TIE};
use crate::dsp::inlet;

const PATTERNS: &[u8; 22 * 2] = include_bytes!("tables/arp-patterns.u16le");
const EUCLIDEAN: &[u8; 1024 * 4] = include_bytes!("tables/euclidean.u32le");
const DIVISIONS: [u8; 12] = [96, 48, 32, 24, 16, 12, 8, 6, 4, 3, 2, 1];

struct Settings {
    mode: u8,
    division: u8,
    gate_ticks: u16,
    octaves: i8,
    direction: u8,
    pattern: u32,
    length: u8,
    rotate: u8,
}

impl Settings {
    fn new(ctx: &ProcessCtx<'_>) -> Self {
        let control = |port, max| (ctx.ins.control(port) as usize).min(max);
        let length = control(16, 32);
        let pattern = if length == 0 {
            let i = control(15, 21) * 2;
            u16::from_le_bytes([PATTERNS[i], PATTERNS[i + 1]]).into()
        } else {
            let fill = control(17, 32);
            let index = (length - 1) * 32 + fill;
            // The table has no entry after its 32-step, 31-pulse pattern.
            if index == 1024 {
                u32::MAX
            } else {
                let i = index * 4;
                u32::from_le_bytes(EUCLIDEAN[i..i + 4].try_into().unwrap())
            }
        };
        Self {
            mode: control(10, 2) as u8,
            division: DIVISIONS[control(11, 11)],
            gate_ticks: control(12, 48).max(1) as u16,
            octaves: control(13, 4).max(1) as i8,
            direction: control(14, 5) as u8,
            pattern,
            length: if length == 0 { 16 } else { length as u8 },
            rotate: if length == 0 {
                0
            } else {
                control(18, 32) as u8
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Part {
    rng: u32,
    remaining: u16,
    prescaler: u8,
    step: u8,
    arp_note: i8,
    octave: i8,
    direction: i8,
    mode: u8,
    clock: u8,
    reset: u8,
    held: [u8; 4],
    order: [u8; 4],
    count: u8,
    output_note: [u8; 4],
    output_gate: [u8; 4],
    record_flags: u8,
    recorder: Recorder,
    previous_direction: u8,
    padding: [u8; 3],
}

impl Part {
    fn keys(&mut self, ctx: &ProcessCtx<'_>, i: usize, velocity: u8) {
        for lane in 0..4 {
            let new = if inlet(ctx, 4 + lane, i) > 0. {
                ctx.ins.control(lane).round().clamp(0., 127.) as u8
            } else {
                255
            };
            if new == self.held[lane] {
                continue;
            }
            let count = usize::from(self.count);
            if let Some(pos) = self.order[..count]
                .iter()
                .position(|&v| usize::from(v) == lane)
            {
                self.order.copy_within(pos + 1..count, pos);
                self.count -= 1;
            }
            self.held[lane] = new;
            if new != 255 {
                self.order[usize::from(self.count)] = lane as u8;
                self.count += 1;
                self.recorder.enter(new, velocity);
            }
        }
    }

    fn start(&mut self, s: &Settings) {
        self.prescaler = 0;
        self.step = 0;
        self.remaining = 0;
        self.output_gate.fill(0);
        (self.arp_note, self.octave, self.direction) = if s.direction == 1 {
            (self.count as i8 - 1, s.octaves - 1, -1)
        } else {
            (0, 0, 1)
        };
    }

    fn advance_arp(&mut self, s: &Settings, count: i8) {
        if count == 1 && s.octaves == 1 {
            self.arp_note = 0;
            self.octave = 0;
        } else if s.direction == 3 {
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            self.octave = ((self.rng >> 16 & 255) % s.octaves as u32) as i8;
            self.arp_note = ((self.rng >> 24) % count as u32) as i8;
        } else {
            loop {
                if self.arp_note < 0 || self.arp_note >= count {
                    self.octave += self.direction;
                    self.arp_note = if self.direction > 0 { 0 } else { count - 1 };
                }
                if (0..s.octaves).contains(&self.octave) {
                    break;
                }
                if s.direction != 2 {
                    self.octave = if self.direction > 0 { 0 } else { s.octaves - 1 };
                    break;
                }
                self.direction = -self.direction;
                self.arp_note = if self.direction > 0 { 1 } else { count - 2 };
                self.octave = if self.direction > 0 { 0 } else { s.octaves - 1 };
            }
        }
    }

    fn arpeggiate(&mut self, s: &Settings) {
        let bit = (self.step + s.rotate) % s.length;
        self.step = (self.step + 1) % s.length;
        if self.count == 0 || s.pattern & (1 << bit) == 0 {
            return;
        }
        let mut notes = [0; 4];
        let mut count = 0;
        for &lane in &self.order[..usize::from(self.count)] {
            let note = self.held[usize::from(lane)];
            if !notes[..count].contains(&note) {
                notes[count] = note;
                count += 1;
            }
        }
        self.advance_arp(s, count as i8);
        self.output_gate.fill(0);
        if s.direction == 5 {
            self.output_note[..count].copy_from_slice(&notes[..count]);
            self.output_gate[..count].fill(1);
        } else {
            if s.direction != 4 {
                notes[..count].sort_unstable();
            }
            let mut note = notes[self.arp_note as usize] + 12 * self.octave as u8;
            while note > 127 {
                note -= 12;
            }
            self.output_note[0] = note;
            self.output_gate[0] = 1;
        }
        self.arp_note += self.direction;
        self.remaining = s.gate_ticks;
    }

    fn sequence(&mut self, s: &Settings, external: Option<&Phrase>) {
        let phrase = external.unwrap_or(&self.recorder.phrase);
        if phrase.len == 0 {
            self.output_gate.fill(0);
            self.step = 0;
            return;
        }
        self.step %= phrase.len;
        let current = phrase.steps[usize::from(self.step)];
        if current.key < REST {
            let mut note = i16::from(current.key);
            if self.count > 0 {
                let lane = self.order[usize::from(self.count - 1)];
                note += i16::from(self.held[usize::from(lane)]) - i16::from(phrase.root());
                while note > 127 {
                    note -= 12;
                }
                while note < 0 {
                    note += 12;
                }
            }
            let note = note as u8;
            // A slide triggers the new pitch before releasing the old one.
            let same = self.output_gate[0] != 0 && self.output_note[0] == note;
            self.output_gate[0] = u8::from(!(current.slid() && same));
            self.output_note[0] = note;
            self.output_note[1] = current.velocity & 127;
            self.remaining = s.gate_ticks;
        }
        self.step = (self.step + 1) % phrase.len;
        let next = phrase.steps[usize::from(self.step)];
        if next.key == TIE || next.slid() {
            self.remaining = self.remaining.saturating_add(u16::from(s.division));
        }
    }

    fn tick(&mut self, s: &Settings, external: Option<&Phrase>) {
        if self.prescaler == 0 {
            if s.mode == 2 {
                self.sequence(s, external);
            } else {
                self.arpeggiate(s);
            }
        }
        if self.remaining == 0 {
            self.output_gate.fill(0);
        } else {
            self.remaining -= 1;
        }
        self.prescaler += 1;
        if self.prescaler >= s.division {
            self.prescaler = 0;
        }
    }

    fn passthrough(&mut self, ctx: &mut ProcessCtx<'_>) {
        for lane in 0..4 {
            ctx.outs.audio(lane).fill(ctx.ins.control(lane));
            let gate = ctx.ins.audio(4 + lane);
            let out = ctx.outs.audio(4 + lane);
            if gate.len() == out.len() {
                out.copy_from_slice(gate);
            } else {
                out.fill(ctx.ins.control(4 + lane));
            }
        }
    }
}

impl Unit for Part {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.rng = 0x21;
        self.held.fill(255);
        self.passthrough(ctx);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let extended = ctx.ins.len() >= 25;
        let recording = if extended {
            (ctx.ins.control(20) as u8).min(2)
        } else {
            0
        };
        self.recorder.set_mode(recording);
        if ctx.ins.control(10) < 1. && recording == 0 {
            self.mode = 0;
            self.held.fill(255);
            self.count = 0;
            self.clock = 0;
            self.reset = 0;
            self.record_flags = 0;
            self.passthrough(ctx);
            return DoneAction::Nothing;
        }
        let s = Settings::new(ctx);
        if self.previous_direction != s.direction {
            self.direction = if s.direction == 1 { -1 } else { 1 };
            self.previous_direction = s.direction;
        }
        let slot = if extended { ctx.ins.control(19) } else { -1. };
        let external = if s.mode == 2 && slot != -1. {
            Some(Phrase::from_slot(ctx, slot).unwrap_or_else(Phrase::zeroed))
        } else {
            None
        };
        let velocity = if recording == 0 {
            0
        } else {
            (ctx.ins.control(24) as u8).min(127) | (u8::from(ctx.ins.control(23) > 0.) << 7)
        };
        for i in 0..ctx.outs.audio(0).len() {
            self.keys(ctx, i, velocity);
            if recording != 0 {
                let flags =
                    u8::from(inlet(ctx, 21, i) > 0.) | (u8::from(inlet(ctx, 22, i) > 0.) << 1);
                let rising = flags & !self.record_flags;
                if rising & 1 != 0 {
                    self.recorder.enter(REST, 0);
                }
                if rising & 2 != 0 {
                    self.recorder.enter(TIE, 0);
                }
                self.record_flags = flags;
            } else {
                self.record_flags = 0;
            }
            let reset = u8::from(inlet(ctx, 9, i) > 0.);
            let clock = u8::from(inlet(ctx, 8, i) > 0.);
            if self.mode != s.mode || (reset > self.reset) {
                self.start(&s);
            }
            if clock > self.clock && s.mode != 0 {
                self.tick(&s, external.as_ref());
            }
            self.mode = s.mode;
            self.clock = clock;
            self.reset = reset;
            for lane in 0..4 {
                ctx.outs.audio(lane)[i] = f32::from(self.output_note[lane]);
                ctx.outs.audio(lane + 4)[i] = f32::from(self.output_gate[lane]);
            }
        }
        if s.mode == 0 {
            self.passthrough(ctx);
        }
        DoneAction::Nothing
    }
}
