//! Single-segment CV processors at the original 31.25 kHz update rate.
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

use crate::dsp::{held_sample_width, inlet, lookup_pitch_ratio};

const RATE: f64 = 31_250.;
const PORTAMENTO: &[u8; 512 * 4] = include_bytes!("tables/portamento.f32le");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Cv {
    remaining: f64,
    delay: [i16; 576],
    edges: [u8; 128],
    write: u32,
    edge_write: u32,
    step: u32,
    gate: u32,
    pending_edge: u32,
    phase: f32,
    aux: f32,
    primary: f32,
    increment: f32,
    lowpass: f32,
    value: f32,
    output: [f32; 2],
    function: u32,
}

impl Cv {
    fn tick(&mut self, mode: u32, primary: f32, high: bool, coefficient: f32, delay: f32) {
        if self.step == 0 {
            self.increment = (primary - self.primary) * 0.125;
        }
        self.step = (self.step + 1) % 8;
        self.primary += self.increment;
        let mut active = true;
        let value = match mode {
            3 => {
                let frequency = delay.recip();
                let clock = (575. * frequency).min(1.);
                self.phase += clock;
                self.lowpass += clock * (self.primary - self.lowpass);
                if self.phase >= 1. {
                    self.phase -= 1.;
                    self.delay[self.write as usize] = (self.lowpass * 32768.) as i16;
                    self.write = (self.write + 575) % 576;
                }
                self.aux += frequency;
                if self.aux >= 1. {
                    self.aux -= 1.;
                }
                active = self.aux < 0.5;
                let d = delay.min(575.) - self.phase;
                let i = (self.write as usize + d as usize) % 576;
                let a = self.delay[i] as f32 / 32768.;
                let b = self.delay[(i + 1) % 576] as f32 / 32768.;
                self.value += clock * ((a + (b - a) * d.fract()) - self.value);
                self.value
            }
            _ => {
                if mode == 2 {
                    self.edges[self.edge_write as usize] = self.pending_edge as u8;
                    self.edge_write = (self.edge_write + 127) % 128;
                    if self.edges[((self.edge_write + 62) % 128) as usize] != 0 {
                        self.value = self.primary;
                    }
                    active = high;
                } else {
                    self.value = self.primary;
                }
                self.lowpass += coefficient * (self.value - self.lowpass);
                self.lowpass
            }
        };
        self.pending_edge = 0;
        self.output = [value, f32::from(active)];
    }
}

impl Unit for Cv {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for lane in 0..2 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(3) as u32;
        if self.function != mode {
            *self = Self {
                function: mode,
                ..Self::zeroed()
            };
        }
        if !(1..=3).contains(&mode) {
            return self.init(ctx);
        }
        let knob = ctx.ins.control(2).clamp(0., 1.);
        let i = ((knob * 512.) as usize).min(511) * 4;
        let coefficient = f32::from_le_bytes(PORTAMENTO[i..i + 4].try_into().unwrap());
        let delay = lookup_pitch_ratio((knob - 0.5) * 72.) * 0.5 * RATE as f32;
        for i in 0..ctx.outs.audio(0).len() {
            let high = inlet(ctx, 0, i) > 0.;
            self.pending_edge |= u32::from(high && self.gate == 0);
            self.gate = u32::from(high);
            let primary = inlet(ctx, 1, i).clamp(-1., 2.);
            let mut left = RATE;
            let mut sum = 0.;
            while left > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut left);
                if tick {
                    self.tick(mode, primary, high, coefficient, delay);
                }
                sum += f64::from(self.output[0]) * width;
            }
            ctx.outs.audio(0)[i] = (sum / RATE) as f32;
            ctx.outs.audio(1)[i] = self.output[1];
        }
        DoneAction::Nothing
    }
}
