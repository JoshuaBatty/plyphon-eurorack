//! A group of up to six gated segments or one free-running modulation oscillator.
//! Ramp and hold segments advance by elapsed time. A step waits for a new edge.

pub(crate) mod cv;
pub(crate) mod oscillator;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Segments {
    active: u32,
    index: u32,
    phase: f32,
    start: f32,
    value: f32,
    gate: f32,
    lfo_phase: f64,
}

impl Segments {
    /// Renders the unipolar output of one free-running, looping ramp.
    fn render_lfo(&mut self, ctx: &mut ProcessCtx<'_>) {
        let period = ctx.ins.control(6);
        let period = if period.is_finite() {
            period.clamp(0.001, 30.)
        } else {
            0.01
        };
        let increment = 1. / (f64::from(period) * ctx.audio.sample_rate);
        let shape = ctx.ins.control(5);
        let centered = if shape.is_finite() {
            shape.clamp(0., 1.) - 0.5
        } else {
            0.
        };
        let shape = 2. + 9.999_999 * centered / (1. + 3. * centered.abs());
        let slope = (shape * 0.5).min(0.5);
        let plateau_width = (shape - 3.).max(0.);
        let sine_mix = (1. - (shape - 2.).abs()).max(0.);
        let rise = slope.recip();
        let fall = (1. - slope).recip();
        let plateau = 0.5 * (1. - plateau_width);
        let normalization = plateau.recip();

        // A return to the segment group waits for a fresh trigger edge.
        self.active = 0;
        self.value = 0.;
        self.gate = ctx
            .ins
            .audio(0)
            .last()
            .copied()
            .unwrap_or_else(|| ctx.ins.control(0));
        let Some((signal, stage)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        stage.fill(1.);
        for sample in signal {
            self.lfo_phase += increment;
            if self.lfo_phase >= 1. {
                self.lfo_phase = self.lfo_phase.fract();
            }
            let mut phase = self.lfo_phase as f32 + 0.25 * plateau_width;
            if phase > 1. {
                phase -= 1.;
            }
            let triangle = if phase < slope {
                rise * phase
            } else {
                1. - (phase - slope) * fall
            };
            let triangle = (triangle - 0.5).clamp(-plateau, plateau) * normalization;
            let wave = if sine_mix > 0. {
                let sine = -(std::f32::consts::TAU * phase).cos();
                triangle + sine_mix * (sine - triangle)
            } else {
                triangle
            };
            *sample = 0.5 * wave + 0.5;
        }
    }

    fn advance(
        &mut self,
        count: usize,
        loop_start: usize,
        loop_end: usize,
        gate: bool,
        step: bool,
    ) {
        let next = self.index as usize + 1;
        let looping = loop_start != 0
            && loop_start <= loop_end
            && next == loop_end
            && (gate || loop_end == count || step);
        if !looping && next >= count {
            self.active = 0;
            return;
        }
        self.index = if looping { loop_start - 1 } else { next } as u32;
        self.phase = 0.;
        self.start = self.value;
    }
}

impl Unit for Segments {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for lane in 0..2 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.len() > 22 && ctx.ins.control(22) >= 0.5 {
            self.render_lfo(ctx);
            return DoneAction::Nothing;
        }
        self.lfo_phase = 0.;
        let count = (ctx.ins.control(1) as usize).clamp(1, 6);
        let loop_start = (ctx.ins.control(2) as usize).min(count);
        let loop_end = (ctx.ins.control(3) as usize).min(count);
        let kinds: [usize; 6] =
            std::array::from_fn(|i| (ctx.ins.control(4 + 3 * i) as usize).min(2));
        let levels: [f32; 6] = std::array::from_fn(|i| ctx.ins.control(5 + 3 * i).clamp(0., 1.));
        let increments: [f32; 6] = std::array::from_fn(|i| {
            (ctx.audio.sample_rate as f32 * ctx.ins.control(6 + 3 * i).clamp(0.001, 30.)).recip()
        });
        let gates = ctx.ins.audio(0);
        let gate_dc = ctx.ins.control(0);
        let Some((signal, stage)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        self.index = self.index.min(count as u32 - 1);
        for i in 0..signal.len() {
            let gate = gates.get(i).copied().unwrap_or(gate_dc);
            let edge = gate > 0. && self.gate <= 0.;
            self.gate = gate;
            if edge {
                if self.active != 0 && kinds[self.index as usize] == 2 {
                    self.advance(count, loop_start, loop_end, true, true);
                } else {
                    self.index = 0;
                    self.active = 1;
                    self.phase = 0.;
                    self.start = self.value;
                }
            }
            if self.active != 0 {
                let index = self.index as usize;
                let kind = kinds[index];
                let mut target = levels[index];
                if kind == 0 {
                    target = if index + 1 == count {
                        0.
                    } else if kinds[index + 1] != 0 {
                        levels[index + 1]
                    } else if index == 0 {
                        1.
                    } else {
                        target
                    };
                }
                self.phase = (self.phase + increments[index]).min(1.);
                self.value = if kind == 1 {
                    target
                } else {
                    self.start + self.phase * (target - self.start)
                };
                stage[i] = (index + 1) as f32;
                if self.phase >= 1. && kind != 2 {
                    self.advance(count, loop_start, loop_end, gate > 0., false);
                }
            } else {
                stage[i] = 0.;
            }
            signal[i] = self.value;
        }
        DoneAction::Nothing
    }
}
