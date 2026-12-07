//! Plaits' shared trigger decay and its three bipolar modulation amounts.
use super::{block::Parameters, finite_control};
use plyphon_unit::unit::ProcessCtx;

pub(super) struct Depths {
    pub raw: [f32; 3],
    amounts: [f32; 3],
    retention: f32,
}
impl Depths {
    pub(super) fn read(ctx: &ProcessCtx<'_>) -> Self {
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
            raw,
            amounts: raw.map(|x| x * (x.abs() - 0.05).max(0.05) * 1.05),
            retention: 1. - 0.1 * crate::dsp::lookup_pitch_ratio(-96. * decay),
        }
    }
    pub(super) fn advance(&self, state: &mut f32, rise: bool) {
        if rise {
            *state = 1.;
        }
        *state *= self.retention;
    }
    pub(super) fn apply(&self, mut p: Parameters, model: u32, value: f32) -> Parameters {
        if !p.patched {
            return p;
        }
        let voice = if model == 15 {
            (2. - p.harmonics * 6.).clamp(0., 1.)
        } else {
            1.
        };
        if self.raw[0] != 0. {
            p.note = (p.note + self.amounts[0] * (voice * value * value * 48.)).clamp(-119., 120.);
        }
        if model != 23 {
            p.timbre = (p.timbre + self.amounts[1] * value).clamp(0., 1.);
        }
        p.morph = (p.morph + self.amounts[2] * (voice * value)).clamp(0., 1.);
        p
    }
}
