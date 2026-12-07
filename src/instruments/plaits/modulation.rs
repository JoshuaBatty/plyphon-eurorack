//! Plaits' shared trigger decay and its three bipolar modulation amounts.
use super::{block::Parameters, finite_control};
use plyphon_unit::unit::ProcessCtx;

pub(super) struct Depths<'a> {
    pub external: [Option<(&'a [f32], f32)>; 3],
    pub raw: [f32; 3],
    amounts: [f32; 3],
    retention: f32,
}
impl<'a> Depths<'a> {
    pub(super) fn read(ctx: &ProcessCtx<'a>) -> Self {
        let raw = if ctx.ins.len() >= 14 {
            [11, 12, 13].map(|i| finite_control(ctx, i, 0.).clamp(-1., 1.))
        } else {
            [0.; 3]
        };
        let decay = if ctx.ins.len() >= 9 {
            finite_control(ctx, 7, 0.5).clamp(0., 1.)
        } else {
            0.5
        };
        Self {
            external: std::array::from_fn(|lane| {
                (ctx.ins.len() == 24 && ctx.ins.control(21 + lane) > 0.5)
                    .then(|| (ctx.ins.audio(18 + lane), ctx.ins.control(18 + lane)))
            }),
            raw,
            amounts: raw.map(|x| x * (x.abs() - 0.05).max(0.05) * 1.05),
            retention: 1. - 0.1 * crate::dsp::lookup_pitch_ratio(-96. * decay),
        }
    }
    pub(super) fn active(&self, gated: bool) -> bool {
        self.raw
            .iter()
            .enumerate()
            .any(|(i, &x)| x != 0. && (gated || self.external[i].is_some()))
    }

    pub(super) fn advance(&self, state: &mut f32, rise: bool) {
        if rise {
            *state = 1.;
        }
        *state *= self.retention;
    }
    pub(super) fn apply(
        &self,
        mut p: Parameters,
        model: u32,
        value: f32,
        frame: usize,
    ) -> Parameters {
        if !p.patched && self.external.iter().all(Option::is_none) {
            return p;
        }
        let voice = if model == 15 {
            (2. - p.harmonics * 6.).clamp(0., 1.)
        } else {
            1.
        };
        let source = |lane: usize, envelope: f32| {
            if let Some((samples, scalar)) = self.external[lane] {
                let cv = samples.get(frame).copied().unwrap_or(scalar);
                if cv.is_finite() {
                    cv
                } else {
                    0.
                }
            } else if p.patched {
                envelope
            } else {
                0.
            }
        };
        let pitch = source(0, voice * value * value * 48.);
        let timbre = source(1, if model == 23 { 0. } else { value });
        let morph = source(2, voice * value);
        if self.raw[0] != 0. {
            p.note = (p.note + self.amounts[0] * pitch).clamp(-119., 120.);
        }
        p.timbre = (p.timbre + self.amounts[1] * timbre).clamp(0., 1.);
        p.morph = (p.morph + self.amounts[2] * morph).clamp(0., 1.);
        p
    }
}
