//! Four divide-down oscillators, stereo filtering and a three-tap ensemble.

use super::{
    block::{frequency, Parameters, SIZE},
    chord::{select_chord, CHORDS},
    oscillator::StringSynthOscillator,
    SINE,
};
use crate::dsp::lookup_pitch_ratio as ratio;
use bytemuck::{Pod, Zeroable};

const REG: [[f32; 6]; 11] = [
    [1., 0., 0., 0., 0., 0.],
    [0.5, 0., 0.5, 0., 0., 0.],
    [0.4, 0., 0.2, 0., 0.4, 0.],
    [0.3, 0., 0., 0.3, 0., 0.4],
    [0.3, 0., 0., 0., 0., 0.7],
    [0.2, 0., 0., 0.2, 0., 0.6],
    [0., 0.2, 0.1, 0., 0.2, 0.5],
    [0., 0.3, 0., 0.3, 0., 0.4],
    [0., 0.4, 0., 0.3, 0., 0.3],
    [0., 0.5, 0., 0.5, 0., 0.],
    [0., 1., 0., 0., 0., 0.],
];
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct StringMachine {
    voices: [StringSynthOscillator; 4],
    filters: [[f32; 2]; 2],
    chord: i32,
    morph: f32,
    phases: [u32; 2],
    head: u32,
}
impl StringMachine {
    pub(super) fn init(&mut self, memory: &mut [f32]) {
        *self = Self::zeroed();
        for v in &mut self.voices {
            v.init();
        }
        memory[..1024].fill(0.);
    }
    fn ensemble(&mut self, l: &mut f32, r: &mut f32, timbre: f32, buf: &mut [f32]) {
        let amount = (timbre - 0.5).abs() * 2.;
        let depth = 0.35 + 0.65 * timbre;
        let dry = 1. - amount * 0.5;
        self.phases[0] = self.phases[0].wrapping_add(67289);
        self.phases[1] = self.phases[1].wrapping_add(589980);
        let lfo = |offset| {
            let s = |phase: u32| {
                let i = (phase.wrapping_add(offset) >> 23) as usize * 4;
                f32::from_le_bytes(SINE[i..i + 4].try_into().unwrap())
            };
            s(self.phases[0]) * (depth * 160.) + s(self.phases[1]) * (depth * 16.) + 192.
        };
        self.head = self.head.wrapping_sub(1) & 1023;
        let head = self.head as usize;
        buf[head] = *l;
        buf[(head + 512) & 1023] = *r;
        let read = |line, delay: f32| {
            let i: usize = (head + line + delay as usize) & 1023;
            let a = buf[i];
            (a + (buf[(i + 1) & 1023] - a) * delay.fract()) * 0.33
        };
        let [a, b, c] = [0, 1417339207, 2834678415].map(lfo);
        let wl = read(0, a) + read(0, b) + read(512, c);
        let wr = read(512, a) + read(512, b) + read(0, c);
        *l = wl * amount + *l * dry;
        *r = wr * amount + *r * dry;
    }
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        lanes: &mut [[f32; SIZE]; 2],
        memory: &mut [f32],
    ) {
        self.morph += 0.1 * (p.morph - self.morph);
        select_chord(&mut self.chord, p.harmonics);
        let r = self.morph.max(0.) * 9.999;
        let mut harmonics = [0.; 8];
        for (i, h) in harmonics[..6].iter_mut().enumerate() {
            let a = REG[r as usize][i];
            *h = a + (REG[r as usize + 1][i] - a) * r.fract();
        }
        lanes.fill([0.; SIZE]);
        let f = frequency(p.note) * 0.998;
        for (i, (v, note)) in self
            .voices
            .iter_mut()
            .zip(CHORDS[self.chord as usize])
            .enumerate()
        {
            let hz = f * ratio(note);
            v.render(
                hz,
                &harmonics,
                0.25 * (4. - hz * 32.).clamp(0., 1.),
                &mut lanes[i & 1],
            );
        }
        let cutoff = 2.2 * f * ratio(120. * p.timbre);
        let rates = [cutoff, cutoff * 1.5].map(|f| std::f32::consts::TAU * f.min(0.158));
        let [left, right] = lanes;
        for (l, r) in left.iter_mut().zip(right) {
            // Chamberlin state-variable filters, with unit damping.
            let [a, b] = std::array::from_fn(|i| {
                let [lp, bp] = &mut self.filters[i];
                let input = if i == 0 { *l } else { *r };
                let notch = input - *bp;
                *lp += rates[i] * *bp;
                *bp += rates[i] * (notch - *lp);
                *lp
            });
            *l = 0.66 * a + 0.33 * b;
            *r = 0.66 * b + 0.33 * a;
            self.ensemble(l, r, p.timbre, memory);
        }
    }
}
