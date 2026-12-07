//! Four looping Tides 2018 phase ramps from the control and audio ratio banks.

pub(crate) mod generator;
mod shaper;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

// Each entry packs a frequency multiplier followed by its repeat period in master cycles.
const RATIOS: &[u8; 2 * 21 * 4 * 5] = include_bytes!("tables/ratios.bin");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ratio {
    factor: f32,
    period: u32,
}

fn ratios(audio: bool, index: u32) -> [Ratio; 4] {
    let row = usize::from(audio) * 21 + index as usize;
    std::array::from_fn(|lane| {
        let i = (4 * row + lane) * 5;
        Ratio {
            factor: f32::from_le_bytes(RATIOS[i..i + 4].try_into().unwrap()),
            period: u32::from(RATIOS[i + 4]),
        }
    })
}

fn select(shift: f32, previous: u32) -> u32 {
    let scaled = shift * 21. - 0.5;
    let bias = if scaled > previous as f32 {
        -0.05
    } else {
        0.05
    };
    ((scaled + bias + 0.5) as u32).min(20)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Ramps {
    master: f32,
    phase: [f32; 4],
    wraps: [u32; 4],
    current: [Ratio; 4],
    selected: u32,
    frequency: f32,
    increment: f32,
    substep: u32,
    gate: u32,
}

impl Ramps {
    fn silence(&mut self, ctx: &mut ProcessCtx<'_>, gate: bool) {
        *self = Self {
            gate: u32::from(gate),
            frequency: 0.01,
            current: [Ratio {
                factor: 1.,
                period: 1,
            }; 4],
            ..Self::zeroed()
        };
        for lane in 0..4 {
            ctx.outs.audio(lane).fill(0.);
        }
    }

    fn advance(&mut self, audio: bool, next: &[Ratio; 4], reset: bool) {
        if audio {
            for (phase, ratio) in self.phase.iter_mut().zip(next) {
                *phase = if reset {
                    0.
                } else {
                    (*phase + (self.frequency * ratio.factor).min(0.25)).fract()
                };
            }
        } else {
            if reset {
                self.master = 0.;
                self.wraps.fill(0);
                self.current = *next;
            } else {
                self.master += self.frequency;
            }
            if self.master >= 1. {
                self.master -= 1.;
                // Each lane adopts its pending ratio at the end of its own period.
                for (i, &ratio) in next.iter().enumerate() {
                    self.wraps[i] += 1;
                    if self.wraps[i] >= self.current[i].period {
                        self.current[i] = ratio;
                        self.wraps[i] = 0;
                    }
                }
            }
            for (i, phase) in self.phase.iter_mut().enumerate() {
                *phase = ((self.master + self.wraps[i] as f32) * self.current[i].factor).fract();
            }
        }
    }
}

impl Unit for Ramps {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.silence(ctx, false);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(3) as u32;
        let reset = ctx.ins.audio(0);
        let dc = ctx.ins.control(0);
        if mode < 3 {
            let high = reset.last().copied().unwrap_or(dc) > 0.;
            self.silence(ctx, high);
            return DoneAction::Nothing;
        }
        let audio = mode >= 4;
        let target =
            (ctx.ins.control(1).clamp(0.02, 4000.) / ctx.audio.sample_rate as f32).min(0.25);
        let shift = ctx.ins.control(2);
        let mut next = ratios(audio, self.selected);
        for i in 0..ctx.outs.audio(0).len() {
            if self.substep == 0 {
                // The original interpolates pitch over groups of eight samples.
                self.increment = (target - self.frequency) / 8.;
                let index = select(shift, self.selected);
                if index != self.selected {
                    self.selected = index;
                    next = ratios(audio, index);
                }
            }
            self.substep = (self.substep + 1) % 8;
            self.frequency += self.increment;
            let high = reset.get(i).copied().unwrap_or(dc) > 0.;
            self.advance(audio, &next, high && self.gate == 0);
            self.gate = u32::from(high);
            for lane in 0..4 {
                ctx.outs.audio(lane)[i] = self.phase[lane];
            }
        }
        DoneAction::Nothing
    }
}
