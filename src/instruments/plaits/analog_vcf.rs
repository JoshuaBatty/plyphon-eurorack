//! Variable pulse and sub-oscillator through two resonant state-variable filters.

use super::block::{frequency, Parameters, SIZE};
use super::oscillator::{Ramp, VariableShapeOscillator};
use super::soft_clip;
use crate::dsp::{
    filter::{fast_tangent, Filter},
    lookup_pitch_ratio as ratio,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct AnalogVcf {
    osc: VariableShapeOscillator,
    sub: VariableShapeOscillator,
    filters: [Filter; 2],
    cutoff: f32,
    stage2: f32,
    q: f32,
    gain: f32,
    sub_gain: f32,
}

impl AnalogVcf {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        self.osc.init();
        self.sub.init();
    }
    pub(super) fn fill(&mut self, p: &Parameters, lanes: &mut [[f32; SIZE]; 2]) {
        let f = frequency(p.note);
        let shape = ((p.morph - 0.25) * 2. + 0.5).clamp(0.5, 1.);
        let pw = if p.morph > 0.75 {
            2.5 - p.morph * 2.
        } else {
            (p.morph - 0.5) * 2. + 0.5
        };
        let [main, aux] = lanes;
        self.osc.render(0., f, pw.clamp(0.5, 0.98), shape, main);
        self.sub.render(0., f * 0.501, 0.5, 1., aux);
        let resonance = 2.667 * ((p.harmonics - 0.5).abs() - 0.125).max(0.);
        let r2 = resonance * resonance;
        let mut sub = Ramp::new(
            &mut self.sub_gain,
            ((p.morph - 0.5).abs() - 0.3).max(0.) * 5.,
            SIZE,
        );
        let mut cutoff = Ramp::new(&mut self.cutoff, f * ratio((p.timbre - 0.2) * 120.), SIZE);
        let mut stage2 = Ramp::new(
            &mut self.stage2,
            (1. - (p.harmonics - 0.4) * 4.).clamp(0., 1.),
            SIZE,
        );
        let mut q = Ramp::new(&mut self.q, r2 * r2 * 48., SIZE);
        let mut gain = Ramp::new(
            &mut self.gain,
            ((p.harmonics - 0.7) + 0.85).clamp(0.7 - r2 * 0.3, 1.),
            SIZE,
        );
        for (out, aux) in main.iter_mut().zip(aux) {
            let g = fast_tangent(cutoff.next().min(0.25));
            let q = q.next();
            let gain = gain.next();
            self.filters[0].configure(g, 0.5 + q);
            self.filters[1].configure(g, 0.5 + 0.025 * q);
            let input = soft_clip((*out + *aux * sub.next()) * gain);
            let (hp, _, lp) = self.filters[0].multimode(input);
            let lp = soft_clip(lp * gain);
            *out = lp + stage2.next() * (soft_clip(self.filters[1].tick(lp).1) - lp);
            *aux = soft_clip(hp * gain);
        }
    }
}
