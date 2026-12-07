use super::Ramp;
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in super::super) struct FastSineOscillator {
    x: f32,
    y: f32,
    epsilon: f32,
    amplitude: f32,
}
impl FastSineOscillator {
    pub(in super::super) fn init(&mut self) {
        *self = Self {
            x: 1.,
            ..Self::zeroed()
        };
    }
    pub(in super::super) fn render_add(&mut self, f: f32, amplitude: f32, out: &mut [f32]) {
        self.render(f, amplitude, out, |o, x, _| *o += x);
    }
    pub(in super::super) fn render<T>(
        &mut self,
        f: f32,
        amplitude: f32,
        out: &mut [T],
        mut output: impl FnMut(&mut T, f32, f32),
    ) {
        let len = out.len();
        let amp = if f >= 0.25 {
            0.
        } else {
            amplitude * (1. - f * 4.)
        };
        let a = f.min(0.25) * std::f32::consts::PI;
        let mut e = Ramp::new(&mut self.epsilon, a * (2. - (2. * 0.96 / 6.) * a * a), len);
        let mut am = Ramp::new(&mut self.amplitude, amp, len);
        let norm = self.x * self.x + self.y * self.y;
        if norm <= 0.5 || norm >= 2. {
            let v = f32::from_bits(0x5f3759df - (norm.to_bits() >> 1));
            let scale = v * (1.5 - (norm * 0.5) * v * v);
            self.x *= scale;
            self.y *= scale;
        }
        for o in out {
            let e = e.next();
            self.x += e * self.y;
            self.y -= e * self.x;
            let a = am.next();
            output(o, a * self.x, a * self.y);
        }
    }
}
