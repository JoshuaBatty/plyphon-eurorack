//! Two-times oversampled quadrature scanning of analytic and wavetable surfaces.

use super::{
    block::{frequency, Parameters, SIZE},
    oscillator::{FastSineOscillator, Ramp},
    sine,
    wavetable::wave_sample,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Terrain {
    circle: FastSineOscillator,
    offset: f32,
    surface: f32,
}

fn surface(x: f32, y: f32, index: usize, user: Option<&[u8]>) -> f32 {
    let xy = x * y;
    match index {
        0 => {
            let a = sine(4. + x * 1.273) * 2.;
            (a / (1. + a.abs()) - sine(4. + y * (x + 1.571) * 0.637)) * 0.57
        }
        1 => sine(4. + sine(4. + (x + y) * 0.637) / (0.2 + xy * xy) * 0.159),
        2 => sine(4. + sine(4. + 2.387 * xy) / (0.350 + xy * xy) * 0.159),
        3 => sine(4. + xy / (2. + (5. * ((x - 0.25) * (y + 0.25))).abs()) * 6.366),
        4 => sine(
            0.159 / (0.170 + (y - 0.25).abs())
                + 0.477 / (0.350 + ((x + 0.5) * (y + 1.5)).abs())
                + 4.,
        ),
        5..=7 => {
            let t = ((y + 1.) * 0.5 * 128.).clamp(0., 128.);
            let w = ((x + 1.) * 0.5 * 63.).clamp(0., 63.);
            let at = |row: usize| {
                let wave = (7 - index) * 64 + row.min(63);
                let i = t as usize;
                let a = wave_sample(wave, i);
                let b = wave_sample(wave, i + 1);
                let c = wave_sample(wave, i + 2);
                (b - a) + (c - b - b + a) * t.fract()
            };
            let a = at(w as usize);
            (a + (at(w as usize + 1) - a) * w.fract()) / 1024.
        }
        _ => {
            let Some(table) = user else {
                return 0.;
            };
            let x = ((x + 1.) * 31.).clamp(0., 62.);
            let y = ((y + 1.) * 31.).clamp(0., 62.);
            let at = |row: usize| {
                let i = row * 64 + x as usize;
                let a = table[i] as i8 as f32;
                a + (table[i + 1] as i8 as f32 - a) * x.fract()
            };
            let a = at(y as usize);
            (a + (at(y as usize + 1) - a) * y.fract()) / 128.
        }
    }
}

impl Terrain {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        self.circle.init();
    }
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        user: Option<&[u8]>,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let f = frequency(p.note);
        let att = (1. - 8. * f).max(0.);
        let radius = 0.1 + 0.9 * p.timbre * att * (2. - att);
        let mut path = [[0.; 2]; SIZE * 2];
        self.circle
            .render(f * 0.5, radius, &mut path, |pt, x, y| *pt = [x, y]);
        let mut offset = Ramp::new(&mut self.offset, 1.9 * p.morph - 1., SIZE);
        let n = if user.is_some() { 9. } else { 8. };
        let mut select = Ramp::new(
            &mut self.surface,
            (p.harmonics * 1.05).min(1.) * (n - 1.0001),
            SIZE,
        );
        let [main, aux] = lanes;
        for ((out, aux), pair) in main.iter_mut().zip(aux).zip(path.as_chunks::<2>().0) {
            let dx = offset.next();
            let z = select.next();
            let mut left = 0.;
            let mut right = 0.;
            for &[x, y] in pair {
                let x = x * (1. - dx.abs()) + dx;
                let a = surface(x, y, z as usize, user);
                let b = surface(x, y, z as usize + 1, user);
                let sample = a + (b - a) * z.fract();
                left += sample;
                right += y + sample;
            }
            *out = 0.5 * left;
            *aux = sine(1. + 0.25 * right);
        }
    }
}
