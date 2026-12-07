//! Internal phase-modulated and band-limited carriers at the Warps 96 kHz clock.
use super::panel::BLOCK;
use crate::dsp::filter::{accurate_tangent, Filter};
use bytemuck::{Pod, Zeroable};

const TABLE: &[u8; 1793 * 4] = include_bytes!("tables/carrier.f32le");
fn word(i: usize) -> f32 {
    f32::from_le_bytes(TABLE[4 * i..4 * i + 4].try_into().unwrap())
}

pub(super) fn increment(hz: f32) -> f32 {
    let note = 69. + 12. * (hz / 440.).log2();
    let pitch = ((note * 256.) as i32 + 12288).clamp(0, 65535) as usize;
    word(1281 + (pitch >> 8)) * word(1537 + (pitch & 255))
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Carrier {
    phase: f32,
    increment: f32,
    next: f32,
    low: f32,
    highpass: f32,
    level: f32,
    high: u32,
    seed: u32,
    filter: Filter,
}

impl Carrier {
    pub(super) fn init(&mut self) {
        self.increment = 100. / 96000.;
        self.seed = 0x21;
    }

    pub(super) fn render(
        &mut self,
        shape: u32,
        inc: f32,
        pm: &[f32; BLOCK],
        out: &mut [f32; BLOCK],
    ) -> f32 {
        if shape == 4 {
            self.filter.configure(accurate_tangent(4. * inc), 1.);
            for (x, &external) in out.iter_mut().zip(pm) {
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (self.seed as f32 / 4294967296.) * 2. - 1.;
                let error = external * external - self.level;
                self.level += error * if error > 0. { 0.01 } else { 0.0001 };
                let duck = (1. - 32. * self.level).max(0.);
                *x = self.filter.tick(external + duck * (noise - external)).1;
            }
            return 1.;
        }
        let gain = if shape == 3 {
            0.025 / (0.0002 + self.increment)
        } else {
            1.
        };
        let step = (inc - self.increment) / BLOCK as f32;
        for (x, &external) in out.iter_mut().zip(pm) {
            self.increment += step;
            if shape == 0 {
                self.phase += self.increment;
                if self.phase >= 1. {
                    self.phase -= 1.;
                }
                let phase = ((self.phase * 4294967296.) as u32)
                    .wrapping_add((external * 2147483648.) as i32 as u32);
                let i = (phase >> 22) as usize;
                *x = word(i) + (word(i + 1) - word(i)) * ((phase << 10) as f32 / 4294967296.);
                continue;
            }
            let mut current = self.next;
            self.next = 0.;
            let mut delta = self.increment * (1. + external);
            if delta <= 0. {
                delta = 1e-7;
            }
            self.phase += delta;
            if shape == 1 && self.high == 0 && self.phase >= 0.5 {
                let t = (self.phase - 0.5) / delta;
                current += 0.5 * t * t;
                self.next -= 0.5 * (1. - t) * (1. - t);
                self.high = 1;
            }
            if self.phase >= 1. {
                self.phase -= 1.;
                let t = self.phase / delta;
                current -= 0.5 * t * t;
                self.next += 0.5 * (1. - t) * (1. - t);
                self.high = 0;
            }
            if shape == 1 {
                self.next += f32::from(self.phase >= 0.5);
                current = 128. * (current - 0.5);
                self.low += delta * 0.0625 * (current - self.low);
                *x = self.low;
            } else {
                self.next += self.phase;
                if shape == 2 {
                    self.low += 0.3 * (2. * current - 1. - self.low);
                    *x = self.low;
                } else {
                    self.low += 0.25 * ((self.highpass - current) - self.low);
                    self.highpass = current;
                    *x = 4. * self.low;
                }
            }
        }
        gain
    }
}
