//! Clouds' 32 kHz stereo reverb after the tape feedback tap.
use crate::dsp::{
    held_sample_width,
    reverb::{Model, Reverb},
};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

pub(crate) struct Constructor;

impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.input_rates.len() != 6 || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Room::zeroed(),
            16384 * size_of::<i16>(),
            align_of::<i16>(),
        ))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Room {
    remaining: f64,
    network: Reverb,
    held: [f32; 2],
    freeze_lp: f32,
    tick: u32,
    padding: u32,
}

impl Unit for Room {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.network.reset(32000.);
        ctx.aux.cast_mut::<i16>().fill(0);
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let enabled = ctx.ins.control(2) >= 0.5;
        let frozen = f32::from(ctx.ins.control(3) >= 0.5);
        let reverb = ctx.ins.control(4).clamp(0., 1.);
        let feedback = ctx.ins.control(5).clamp(0., 1.);
        let Some((left, right)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        if !enabled {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        }
        let memory = ctx.aux.cast_mut::<i16>();
        for (i, (l, r)) in left.iter_mut().zip(right).enumerate() {
            let input: [f32; 2] = std::array::from_fn(|ch| {
                ctx.ins
                    .audio(ch)
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| ctx.ins.control(ch))
            });
            let mut time = 32000.;
            let mut sum = [0_f64; 2];
            while time > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut time);
                if tick {
                    if self.tick == 0 {
                        self.freeze_lp += 0.0005 * (frozen - self.freeze_lp);
                    }
                    self.tick = (self.tick + 1) % 32;
                    let amount =
                        (reverb * 0.95 + feedback * (2. - feedback) * self.freeze_lp).clamp(0., 1.);
                    let wet = self.network.tick(
                        Model::Clouds,
                        memory,
                        (input[0] + input[1]) * 0.2,
                        0.35 + 0.63 * amount,
                        0.6 + 0.37 * feedback,
                    );
                    self.held = std::array::from_fn(|ch| {
                        input[ch] + (wet[ch] - input[ch]) * (amount * 0.54)
                    });
                }
                for (total, value) in sum.iter_mut().zip(self.held) {
                    *total += f64::from(value) * width;
                }
            }
            [*l, *r] = sum.map(|s| (s / 32000.) as f32);
        }
        DoneAction::Nothing
    }
}
