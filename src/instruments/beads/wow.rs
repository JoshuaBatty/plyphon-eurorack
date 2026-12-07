//! Variable tape delay with slow wow, flutter and wandering modulation frequency.
use super::seed_clock::uniform;
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Wow {
    line: [[f32; 2]; 128],
    phase: [f32; 3],
    head: u32,
    random_frequency: f32,
    delay: f32,
    step: f32,
    lp: [f32; 2],
}

impl Wow {
    pub(super) fn configure(&mut self, rate: f32, rng: &mut u32) {
        let sine = |phase: &mut f32, frequency: f32| {
            *phase += frequency;
            if *phase >= 1. {
                *phase -= 1.;
            }
            let t = *phase * 1024.;
            let a = (t.floor() * (std::f32::consts::TAU / 1024.)).sin();
            let b = ((t.floor() + 1.) * (std::f32::consts::TAU / 1024.)).sin();
            0.5 + 0.5 * (a + (b - a) * t.fract())
        };
        let hz = 1. / rate;
        if self.random_frequency == 0. {
            self.random_frequency = 0.125 * hz;
        }
        let old = self.phase[0];
        let random = sine(&mut self.phase[0], self.random_frequency * 12.);
        if old < 0.25 && self.phase[0] >= 0.25 {
            self.random_frequency = hz * (0.05 + uniform(rng) * 0.2);
        }
        let wow = sine(
            &mut self.phase[1],
            hz * 0.23 * 12. * (0.5 + 1.5 * random * random),
        );
        let flutter = sine(&mut self.phase[2], hz * 1.99 * 12.);
        let target = 1. + (105. * wow + 17. * flutter) * (1. - 0.4 * random);
        self.step = (target - self.delay) / 12.;
    }
    pub(super) fn tick(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.delay += self.step;
        self.line[self.head as usize] = input;
        self.head = self.head.wrapping_sub(1) & 127;
        let i = self.head as usize + self.delay as usize;
        let a = self.line[i & 127];
        let b = self.line[(i + 1) & 127];
        for ch in 0..2 {
            self.lp[ch] += 0.95 * (a[ch] + (b[ch] - a[ch]) * self.delay.fract() - self.lp[ch]);
        }
        self.lp
    }
}
