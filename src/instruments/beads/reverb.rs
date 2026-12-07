//! Modulated 16-bit delay network shared by both channels of the factory synth.
use bytemuck::{Pod, Zeroable};

const LENGTH: [usize; 10] = [150, 214, 319, 527, 2182, 2690, 4501, 2525, 2197, 6312];
const BASE: [usize; 10] = {
    let mut offsets = [0; 10];
    let mut i = 1;
    while i < 10 {
        offsets[i] = offsets[i - 1] + LENGTH[i - 1] + 1;
        i += 1;
    }
    offsets
};

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Reverb {
    pointer: u32,
    lp: [f32; 2],
    lfo: [[f32; 3]; 2],
}

impl Reverb {
    pub(super) fn init(&mut self, rate: f32) {
        for (lfo, hz) in self.lfo.iter_mut().zip([0.5, 0.3]) {
            let f = 0.25 - hz * (32. / rate);
            let c = 16. * f * (1. - 2. * f);
            *lfo = [c, 0.5, c * 0.25];
        }
    }

    pub(super) fn tick(
        &mut self,
        memory: &mut [i16],
        frame: [f32; 2],
        gains: &[f32; 6],
        time: f32,
        lp: f32,
    ) -> [f32; 2] {
        self.pointer = self.pointer.wrapping_sub(1) & 32767;
        let ptr = self.pointer as usize;
        let lfo = self.lfo.each_mut().map(|[c, y0, y1]| {
            if ptr & 31 == 0 {
                let last = *y0;
                *y0 = *c * last - *y1;
                *y1 = last;
            }
            *y1 + 0.5
        });
        let read = |mem: &[i16], line: usize, tap: usize| {
            f32::from(mem[(ptr + BASE[line] + tap) & 32767]) / 32768.
        };
        let write = |mem: &mut [i16], line: usize, tap: usize, x: f32| {
            mem[(ptr + BASE[line] + tap) & 32767] = (x * 32768.) as i16;
        };
        let interp = |mem: &[i16], line: usize, tap: f32| {
            let a = read(mem, line, tap as usize);
            a + (read(mem, line, tap as usize + 1) - a) * tap.fract()
        };
        let allpass = |mem: &mut [i16], line, x, k: f32| {
            let delay = read(mem, line, LENGTH[line] - 1);
            let v = x + delay * k;
            write(mem, line, 0, v);
            delay + v * -k
        };
        let smear = interp(memory, 0, 10. + 80. * lfo[0]);
        write(memory, 0, 100, smear);
        let mut diffused = (frame[0] + frame[1]) * gains[5];
        for line in 0..4 {
            diffused = allpass(memory, line, diffused, 0.625);
        }
        std::array::from_fn(|ch| {
            let (feedback, tap) = if ch == 0 {
                (9, 6261. + lfo[1] * 50.)
            } else {
                (6, 4460. + lfo[0] * 40.)
            };
            let v = diffused + interp(memory, feedback, tap) * time;
            self.lp[ch] += lp * (v - self.lp[ch]);
            let line = 4 + ch * 3;
            let k = if ch == 0 { -0.625 } else { 0.625 };
            let v = allpass(memory, line, self.lp[ch], k);
            let wet = allpass(memory, line + 1, v, -k);
            write(memory, line + 2, 0, wet);
            frame[ch] * gains[3] + wet * gains[4]
        })
    }
}
