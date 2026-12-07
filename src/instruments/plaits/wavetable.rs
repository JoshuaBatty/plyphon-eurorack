//! Three 8-by-8 factory banks and a fourth bank that permutes the same 192 waves.

use super::block::{frequency, Parameters, A0, SIZE};
use bytemuck::{Pod, Zeroable};

const WAVES: &[u8; 192 * 132 * 2] = include_bytes!("tables/waves.i16le");

pub(super) fn wave_sample(index: usize, sample: usize) -> f32 {
    let offset = (index * 132 + sample) * 2;
    f32::from(i16::from_le_bytes([WAVES[offset], WAVES[offset + 1]]))
}

fn wave(index: usize, phase: f32) -> f32 {
    let points = std::array::from_fn(|i| wave_sample(index, phase as usize + i));
    crate::dsp::hermite(points, phase.fract())
}

fn terrain(position: [f32; 3], phase: f32, user: Option<&[u8; 4096]>) -> f32 {
    let [x, y, z] = position.map(|v| v as usize);
    let [xf, yf, zf] = position.map(f32::fract);
    let lerp = |a, b, t| a + (b - a) * t;
    let bank = |z| {
        let z = if z >= 4 { 7 - z } else { z };
        let read = |x, y| {
            let index = x + y * 8 + z * 64;
            if z != 3 {
                return wave(index, phase);
            }
            let Some(data) = user else {
                return wave(index * 101 % 192, phase);
            };
            let id = usize::from(data[x + y * 8]);
            if id < 192 {
                return wave(id, phase);
            }
            let points = std::array::from_fn(|j| {
                let offset = 64 + 2 * ((id - 192) * 132 + phase as usize + j);
                i16::from_le_bytes([data[offset], data[offset + 1]]) as f32
            });
            crate::dsp::hermite(points, phase.fract())
        };
        lerp(
            lerp(read(x, y), read(x + 1, y), xf),
            lerp(read(x, y + 1), read(x + 1, y + 1), xf),
            yf,
        )
    };
    lerp(bank(z), bank(z + 1), zf)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Wavetable {
    phase: f32,
    pre: [f32; 3],
    position: [f32; 3],
    previous: [f32; 4],
    previous_wave: f32,
    low_pass: f32,
}

impl Wavetable {
    pub(super) fn new() -> Self {
        Self {
            previous: [0., 0., 0., A0],
            ..Self::zeroed()
        }
    }

    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        user: Option<&[u8; 4096]>,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        for ((value, input), coefficient) in self
            .pre
            .iter_mut()
            .zip([p.timbre, p.morph, p.harmonics])
            .zip([0.2, 0.2, 0.05])
        {
            *value += coefficient * (input * 6.9999 - *value);
        }
        let quantize = (self.pre[2] - 3.).clamp(0., 1.);
        let f0 = frequency(p.note);
        let slew = (2. * f0 * (4. - 3. * quantize)).clamp(0.01, 0.1);
        let [x, y, z] = self.pre.map(|v| {
            let fract = v.fract();
            let snap = ((fract - 0.5) * 16.).clamp(-0.5, 0.5) + 0.5;
            v.floor() + (fract + quantize * (snap - fract))
        });
        let targets = [x, y, z, f0];
        let step: [f32; 4] = std::array::from_fn(|i| (targets[i] - self.previous[i]) / SIZE as f32);
        let [main, aux] = lanes;
        for (out, crushed) in main.iter_mut().zip(aux) {
            for (p, s) in self.previous.iter_mut().zip(step) {
                *p += s;
            }
            for (value, target) in self.position.iter_mut().zip(self.previous) {
                *value += slew * (target - *value);
            }
            let f = self.previous[3];
            self.phase += f;
            if self.phase >= 1. {
                self.phase -= 1.;
            }
            let integrated = terrain(self.position, self.phase * 128., user);
            self.low_pass +=
                (128. * f).min(1.) * ((integrated - self.previous_wave) - self.low_pass);
            self.previous_wave = integrated;
            *out = self.low_pass * ((1. / (f * 131072.)) * (0.95 - f));
            *crushed = (*out * 32.).trunc() / 32.;
        }
    }
}
