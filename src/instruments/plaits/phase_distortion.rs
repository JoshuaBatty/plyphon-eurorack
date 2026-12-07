//! Phase distortion and phase modulation with synced and free-running modulators.

use super::block::{frequency, Parameters, SIZE};
use super::oscillator::VariableShapeOscillator;
use super::sine;
use crate::dsp::FM_RATIOS;
use crate::dsp::{lookup_pitch_ratio, table};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct PhaseDistortion {
    synced: VariableShapeOscillator,
    free: VariableShapeOscillator,
}

impl PhaseDistortion {
    pub(super) fn init(&mut self) {
        self.synced.init();
        self.free.init();
    }
    pub(super) fn fill(&mut self, p: &Parameters, lanes: &mut [[f32; SIZE]; 2]) {
        let f = 0.5 * frequency(p.note);
        let fm = (f * lookup_pitch_ratio(table(FM_RATIOS, p.harmonics * 128.))).min(0.25);
        let pw = 0.5 + p.morph * 0.49;
        let amount = 8. * p.timbre * p.timbre * (1. - fm * 3.8);
        let [main, aux] = lanes;
        for (osc, lane, sync) in [(&mut self.synced, main, true), (&mut self.free, aux, false)] {
            let mut phase = [0.; 2 * SIZE];
            osc.render_phase(sync, f, fm, pw, amount, &mut phase);
            for (out, pair) in lane.iter_mut().zip(phase.as_chunks::<2>().0) {
                *out = 0.5 * sine(pair[0] + 0.25) + 0.5 * sine(pair[1] + 0.25);
            }
        }
    }
}
