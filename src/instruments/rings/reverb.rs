//! Rings' modulated stereo allpass reverb with signed 16-bit delay memory.

use bytemuck::{Pod, Zeroable};

pub(super) const MEMORY: usize = 32768;
const LENGTH: [usize; 10] = [150, 214, 319, 527, 2182, 2690, 4501, 2525, 2197, 6312];
const BASE: [usize; 10] = {
    let mut bases = [0; 10];
    let mut i = 1;
    while i < 10 {
        bases[i] = bases[i - 1] + LENGTH[i - 1] + 1;
        i += 1;
    }
    bases
};

struct Lines<'a> {
    memory: &'a mut [i16],
    head: usize,
}

impl Lines<'_> {
    fn read(&self, line: usize, offset: usize) -> f32 {
        f32::from(self.memory[(self.head + BASE[line] + offset) & (MEMORY - 1)]) / 32768.
    }

    fn interpolate(&self, line: usize, position: f32) -> f32 {
        let offset = position as usize;
        let a = self.read(line, offset);
        a + (self.read(line, offset + 1) - a) * (position - offset as f32)
    }

    fn write(&mut self, line: usize, offset: usize, value: f32) {
        self.memory[(self.head + BASE[line] + offset) & (MEMORY - 1)] = (value * 32768.) as i16;
    }

    fn allpass(&mut self, line: usize, input: f32, gain: f32) -> f32 {
        let delayed = self.read(line, LENGTH[line] - 1);
        let value = input + delayed * gain;
        self.write(line, 0, value);
        value * -gain + delayed
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Reverb {
    head: u32,
    lfo: [[f32; 2]; 2],
    coefficient: [f32; 2],
    lowpass: [f32; 2],
}

impl Reverb {
    pub(super) fn reset(&mut self, rate: f32) {
        *self = Self::zeroed();
        for (i, hz) in [0.5, 0.3].into_iter().enumerate() {
            let f = 0.25 - (hz / rate) * 32.;
            self.coefficient[i] = 16. * f * (1. - 2. * f);
            self.lfo[i] = [0.5, self.coefficient[i] * 0.25];
        }
    }

    pub(super) fn tick(&mut self, memory: &mut [i16], input: f32, decay: f32, lp: f32) -> [f32; 2] {
        self.head = self.head.wrapping_sub(1) & (MEMORY as u32 - 1);
        if self.head & 31 == 0 {
            for (i, state) in self.lfo.iter_mut().enumerate() {
                let [current, previous] = *state;
                *state = [self.coefficient[i] * current - previous, current];
            }
        }
        let mut lines = Lines {
            memory,
            head: self.head as usize,
        };
        let mut diffuse = input;
        let gain = 0.625;
        for i in 0..4 {
            diffuse = lines.allpass(i, diffuse, gain);
        }
        let delayed = [
            lines.interpolate(9, 6261. + (self.lfo[1][1] + 0.5) * 50.),
            lines.interpolate(6, 4460. + (self.lfo[0][1] + 0.5) * 40.),
        ];
        let mut wet = [0.; 2];
        for (i, (a, b, delay, g)) in [(4, 5, 6, -gain), (7, 8, 9, gain)].into_iter().enumerate() {
            self.lowpass[i] += lp * (diffuse + delayed[i] * decay - self.lowpass[i]);
            let first = lines.allpass(a, self.lowpass[i], g);
            let second = lines.allpass(b, first, -g);
            lines.write(delay, 0, second);
            wet[i] = 2. * second;
        }
        wet
    }
}
