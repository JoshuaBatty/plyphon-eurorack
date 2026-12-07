//! Two windowed sine formants and a continuously variable simulated filter on AUX.

use super::{
    block::{frequency, Parameters, SIZE},
    oscillator::{GrainletOscillator, ZOscillator},
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Formant {
    grainlets: [GrainletOscillator; 2],
    z: ZOscillator,
    dc: [f32; 2],
}

impl Formant {
    pub(super) fn fill(&mut self, p: &Parameters, lanes: &mut [[f32; SIZE]; 2]) {
        let f0 = frequency(p.note);
        let f1 = frequency(24. + 84. * p.timbre);
        let ratio = crate::dsp::lookup_pitch_ratio(-24. + 48. * p.harmonics);
        let bleed = (1. - 2. * p.harmonics).max(0.);
        let bleed = bleed * (2. - bleed);
        let shape = 0.33 + (p.morph - 0.33) * (1. - f0 * 24.).max(0.);
        let [out, aux] = lanes;
        self.grainlets[0].render(f0, f1, shape, bleed, out);
        self.grainlets[1].render(f0, f1 * ratio, shape, bleed, aux);
        for (v, other) in out.iter_mut().zip(aux.iter()) {
            *v += other;
        }
        self.z.render(
            f0,
            frequency(p.note + 96. * p.timbre),
            p.morph,
            p.harmonics,
            aux,
        );

        let cutoff = 0.3 * f0;
        let pi = std::f32::consts::PI;
        let g = cutoff * (pi + 0.3736 * (pi * pi * pi) * cutoff * cutoff);
        let gi = 1. / (1. + g);
        for (lane, state) in lanes.iter_mut().zip(&mut self.dc) {
            for sample in lane {
                let low = (g * *sample + *state) * gi;
                *sample -= low;
                *state = g * *sample + low;
            }
        }
    }
}
