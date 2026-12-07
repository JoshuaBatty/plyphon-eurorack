//! The 48 kHz pitched oscillator that can replace a voice's pitch CV.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const INCREMENTS: &[u8; 97 * 4] = include_bytes!("tables/increments.u32le");
const SINE: &[u8; 1025 * 2] = include_bytes!("tables/sine.i16le");
const SAW: u32 = 1;
const PULSE_25: u32 = 2;
const TRIANGLE: u32 = 4;
const SINE_WAVE: u32 = 5;

fn phase_increment(note: f32) -> u32 {
    let pitch = (note.clamp(-24., 128.) * 128.).round() as i32;
    let read = |i: usize| u32::from_le_bytes(INCREMENTS[i * 4..][..4].try_into().unwrap());
    let (value, shifts) = crate::dsp::octave_increment(pitch.min(16383), 116, read);
    value >> shifts
}

fn sine(phase: u32) -> i32 {
    let i = (phase >> 22) as usize;
    let read = |i: usize| i32::from(i16::from_le_bytes([SINE[2 * i], SINE[2 * i + 1]]));
    let a = read(i);
    a + (((read(i + 1) - a) * ((phase >> 6) & 0xffff) as i32) >> 16)
}

// Divide one discontinuity between the samples on either side of the edge.
fn blep(offset: u32, increment: u32) -> (i32, i32) {
    let t = (offset / (increment >> 16)).min(65535);
    let rest = 65535 - t;
    (((t * t) >> 18) as i32, -(((rest * rest) >> 18) as i32))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Oscillator {
    clock: f64,
    phase: u32,
    increment: u32,
    next: i32,
    integrator: i32,
    high: u32,
    remaining: u32,
    shape: u32,
    held: i32,
}

impl Oscillator {
    fn tick(&mut self) -> i32 {
        if self.shape == 0 {
            return 0;
        }
        self.phase = self.phase.wrapping_add(self.increment);
        if self.shape == SINE_WAVE {
            return sine(self.phase);
        }
        let mut current = self.next;
        self.next = 0;
        let wrapped = self.phase < self.increment;
        if self.shape == SAW {
            if wrapped {
                let (now, next) = blep(self.phase, self.increment);
                current -= now;
                self.next -= next;
            }
            self.next += (self.phase >> 17) as i32;
        } else {
            let width = if self.shape == PULSE_25 {
                0x4000_0000
            } else {
                0x8000_0000
            };
            if self.high == 0 && self.phase >= width {
                let (now, next) = blep(self.phase - width, self.increment);
                current += now;
                self.next += next;
                self.high = 1;
            }
            if self.high != 0 && wrapped {
                let (now, next) = blep(self.phase, self.increment);
                current -= now;
                self.next -= next;
                self.high = 0;
            }
            if self.phase >= width {
                self.next += 32767;
            }
        }
        let sample = (current - 16384) * 2;
        if self.shape == TRIANGLE {
            let coefficient = (self.increment >> 18) as i32;
            self.integrator += (coefficient * (sample - self.integrator)) >> 15;
            self.integrator * 8
        } else {
            sample
        }
    }
}

impl Unit for Oscillator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let sample = if ctx.ins.control(3) < 1. {
            ctx.ins.control(0)
        } else {
            0.
        };
        ctx.outs.audio(0).fill(sample);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = (ctx.ins.control(3) as u32).min(10);
        let output = ctx.outs.audio(0);
        if mode == 0 {
            self.remaining = 0;
            self.clock = 0.;
            self.held = 0;
            let cv = ctx.ins.audio(0);
            if cv.len() == output.len() {
                output.copy_from_slice(cv);
            } else {
                output.fill(ctx.ins.control(0));
            }
            return DoneAction::Nothing;
        }
        let increment = phase_increment(ctx.ins.control(1));
        let gate = ctx.ins.audio(2);
        let gate_dc = ctx.ins.control(2);
        let rate = ctx.audio.sample_rate.max(1.);
        for (i, sample) in output.iter_mut().enumerate() {
            self.clock += 48_000.;
            while self.clock >= rate {
                self.clock -= rate;
                // Each original 64-sample render captures one pitch, shape and gate.
                if self.remaining == 0 {
                    self.increment = increment;
                    self.shape = if mode > 5 && gate.get(i).copied().unwrap_or(gate_dc) <= 0. {
                        0
                    } else {
                        (mode - 1) % 5 + 1
                    };
                    self.remaining = 64;
                }
                self.remaining -= 1;
                self.held = self.tick();
            }
            *sample = self.held as f32 / 32768.;
        }
        DoneAction::Nothing
    }
}
