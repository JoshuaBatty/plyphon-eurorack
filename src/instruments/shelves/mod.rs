//! Parallel low shelf, two parametric bands and high shelf.

use crate::dsp::{filter::Filter, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Shelves {
    shelves: [f32; 2],
    peaks: [Filter; 2],
}

impl Unit for Shelves {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for port in 0..7 {
            ctx.outs.audio(port).fill(0.0);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let rate = ctx.audio.sample_rate as f32;
        for i in 0..ctx.outs.audio(0).len() {
            let signal = inlet(ctx, 0, i);
            let mut sum = signal;
            for band in 0..4 {
                let hz = inlet(ctx, 1 + band, i).clamp(1.0, rate * 0.45);
                let g = (std::f32::consts::PI * hz / rate).tan();
                let db = inlet(ctx, 5 + band, i).clamp(-90.0, 15.0);
                let gain = 10.0_f32.powf(db * 0.05);
                let weighted = if band == 0 || band == 3 {
                    let state = &mut self.shelves[usize::from(band == 3)];
                    let step = g / (1.0 + g) * (signal - *state);
                    let low = *state + step;
                    *state = low + step;
                    if band == 0 {
                        low
                    } else {
                        signal - low
                    }
                } else {
                    let q = inlet(ctx, 8 + band, i).clamp(0.2, 80.0);
                    let filter = &mut self.peaks[band - 1];
                    filter.configure(g, q);
                    let (bp, lp) = filter.tick(signal);
                    let hp = signal - bp / q - lp;
                    for (tap, value) in [lp, bp, hp].into_iter().enumerate() {
                        ctx.outs.audio(1 + (band - 1) * 3 + tap)[i] = value.clamp(-2.2, 2.2);
                    }
                    bp / q
                };
                sum += weighted * (gain - 1.0);
            }
            ctx.outs.audio(0)[i] = sum.clamp(-2.2, 2.2);
        }
        DoneAction::Nothing
    }
}
