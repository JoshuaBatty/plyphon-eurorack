//! Eight all-pass diffusers, two overlapping pitch heads and the tape tone filters.
use crate::dsp::{
    filter::{fast_tangent, Filter},
    lookup_pitch_ratio,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Effects {
    diffusion: [[f32; 1024]; 2],
    shift: [[i16; 2048]; 2],
    head: u32,
    pitch_head: u32,
    phase: f32,
    size: f32,
    lp: [Filter; 2],
    hp: [Filter; 2],
}

impl Effects {
    pub(super) fn reset_tone_and_pitch(&mut self) {
        self.shift.fill([0; 2048]);
        self.lp.fill(Filter::zeroed());
        self.hp.fill(Filter::zeroed());
    }

    pub(super) fn configure(&mut self, texture: f32, feedback: f32, size: Option<f32>) {
        let low = (0.5 * lookup_pitch_ratio((texture - 0.5).min(0.) * 216.)).min(0.499);
        let high = (0.25 * lookup_pitch_ratio((texture - 1.).max(-0.5) * 216.)).min(0.499);
        for ch in 0..2 {
            self.lp[ch].configure(fast_tangent(low), 1. + 3. * (1. - feedback) * (0.5 - low));
            self.hp[ch].configure(fast_tangent(high), 1.);
        }
        let Some(size) = size else { return };
        if self.size == 0. {
            self.size = 2047.;
        }
        self.size += (128. + (2047. - 128.) * size * size * size - self.size) * 0.05;
    }

    pub(super) fn tick(
        &mut self,
        mut pair: [f32; 2],
        diffusion: f32,
        shift: Option<f32>,
        tone: bool,
    ) -> [f32; 2] {
        self.head = self.head.wrapping_sub(1) & 1023;
        for (ch, x) in pair.iter_mut().enumerate() {
            let mut wet = *x;
            let mut head = self.head as usize;
            for length in [[126, 180, 269, 444], [151, 205, 245, 405]][ch] {
                let line = &mut self.diffusion[ch];
                let delayed = line[(head + length - 1) & 1023];
                let stage = wet + delayed * 0.625;
                line[head] = stage;
                wet = stage * -0.625 + delayed;
                head = (head + length + 1) & 1023;
            }
            *x += diffusion * (wet - *x);
        }
        if let Some(ratio) = shift {
            self.phase += (1. - ratio) / self.size;
            if self.phase >= 1. {
                self.phase -= 1.;
            }
            if self.phase <= 0. {
                self.phase += 1.;
            }
            let tri = 2. * self.phase.min(1. - self.phase);
            let offset = self.phase * self.size;
            let mut half = offset + self.size * 0.5;
            if half >= self.size {
                half -= self.size;
            }
            self.pitch_head = self.pitch_head.wrapping_sub(1) & 2047;
            for (ch, x) in pair.iter_mut().enumerate() {
                let line = &mut self.shift[ch];
                line[self.pitch_head as usize] = (*x * 32768.) as i16;
                let read = |tap: f32| {
                    let idx = self.pitch_head as usize + tap as usize;
                    let a = f32::from(line[idx & 2047]) / 32768.;
                    let b = f32::from(line[(idx + 1) & 2047]) / 32768.;
                    a + (b - a) * tap.fract()
                };
                *x = read(offset) * tri + read(half) * (1. - tri);
            }
        }
        if tone {
            for (ch, x) in pair.iter_mut().enumerate() {
                *x = self.hp[ch].multimode(self.lp[ch].tick(*x).1).0;
            }
        }
        pair
    }
}
