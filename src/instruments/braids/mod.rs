//! Wavetables and fixed-point digital macro oscillators.

mod analog;
mod analog_voice;
mod digital;
mod drums;
mod formants;
mod harmonics;
mod noise;
mod performance;
mod radio;
mod saws;
mod scales;
mod struck;
mod synthesis;
mod waveguides;
mod waveline;

use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

const WAVES: &[u8; 256 * 129] = include_bytes!("tables/waves.u8");
const BANKS: &[u8; 20 * 18] = include_bytes!("tables/banks.u8");
const MAP: &[u8; 256] = include_bytes!("tables/wave-map.u8");
const HARMONICS: u32 = 7;

fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn wave(index: u8, phase: u32) -> f32 {
    let address = usize::from(index) * 129 + (phase >> 25) as usize;
    let fraction = (phase & 0x01ff_ffff) as f32 / 33554432.;
    blend(
        f32::from(WAVES[address]),
        f32::from(WAVES[address + 1]),
        fraction,
    ) / 128.0
        - 1.0
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Wavetable {
    performance: performance::Performance,
    phase: u32,
    gate: f32,
    model: u32,
    digital: digital::Digital,
    harmonics: harmonics::Harmonics,
    synthesis: synthesis::Synthesis,
}

/// Reserves one delay buffer for the comb and the four string and wind models.
pub(crate) struct Constructor;

impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if !matches!(ctx.input_rates.len(), 5 | 6 | 19) || ctx.num_outputs != 1 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Wavetable::zeroed(),
            8192 * size_of::<i16>(),
            align_of::<i16>(),
        ))
    }
}

impl Unit for Wavetable {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.performance.init();
        if ctx.ins.control(3).round() < digital::FM as f32
            && performance::Settings::read(ctx, false).is_none()
        {
            self.process(ctx)
        } else {
            ctx.outs.audio(0).fill(0.);
            DoneAction::Nothing
        }
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = ctx.ins.control(3).round().clamp(0., synthesis::LAST as f32) as u32;
        if model != self.model && model >= digital::FM {
            if model > HARMONICS {
                self.synthesis = synthesis::Synthesis::zeroed();
                self.synthesis.start();
                if model == saws::FIRST + 1 || model >= waveguides::FIRST {
                    ctx.aux.cast_mut::<i16>().fill(0);
                }
            } else if model == HARMONICS {
                self.harmonics = harmonics::Harmonics::zeroed();
            } else {
                self.digital = digital::Digital::zeroed();
                if model == digital::TRIPLE_RING {
                    self.digital.start_ring();
                }
            }
        }
        if self.model != model {
            self.performance.restart_block();
        }
        self.model = model;
        if let Some(settings) = performance::Settings::read(ctx, self.performance.engaged()) {
            self.render_performance(ctx, settings, model);
            return DoneAction::Nothing;
        }
        let frames = ctx.outs.audio(0).len();
        self.performance.observe(ctx, frames);
        if model > HARMONICS {
            self.synthesis.render(ctx, &mut self.gate, model);
            return DoneAction::Nothing;
        } else if model == HARMONICS {
            self.harmonics.render(ctx, &mut self.gate);
            return DoneAction::Nothing;
        } else if model >= digital::FM {
            self.digital.render(ctx, model, &mut self.gate);
            return DoneAction::Nothing;
        }
        let increment = (ctx.ins.control(0).clamp(0., 20_000.) as f64 / ctx.audio.sample_rate
            * 2147483648.) as u32;
        let x = ctx.ins.control(1).clamp(0., 0.99999);
        let y = ctx.ins.control(2).clamp(0., 0.99999);
        let map = ctx.ins.control(3) >= 0.5;
        let (indices, xf, yf) = if map {
            let (x, y) = (x * 15., y * 15.);
            let i = x as usize * 16 + y as usize;
            (
                [MAP[i], MAP[i + 16], MAP[i + 1], MAP[i + 17]],
                x.fract(),
                y.fract(),
            )
        } else {
            let base = (y * 20.) as usize * 18;
            let offset = x * f32::from(BANKS[base]);
            let i = base + 1 + offset as usize;
            (
                [BANKS[i], BANKS[i + 1], BANKS[i], BANKS[i + 1]],
                offset.fract(),
                0.,
            )
        };
        let gates = ctx.ins.audio(4);
        let dc = ctx.ins.control(4);
        for (i, sample) in ctx.outs.audio(0).iter_mut().enumerate() {
            let gate = gates.get(i).copied().unwrap_or(dc);
            let sync = gate > 0. && self.gate <= 0.;
            self.gate = gate;
            *sample = 0.;
            for j in 0..2 {
                self.phase = self.phase.wrapping_add(increment);
                if j == 0 && sync {
                    self.phase = 0;
                }
                let [a, b, c, d] = indices.map(|id| wave(id, self.phase));
                *sample += 0.5 * blend(blend(a, b, xf), blend(c, d, xf), yf);
            }
        }
        DoneAction::Nothing
    }
}
