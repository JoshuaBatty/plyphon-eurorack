//! Two-integrator state-variable filter used by resonant voices.

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Filter {
    g: f32,
    r: f32,
    h: f32,
    state1: f32,
    state2: f32,
}

impl Filter {
    pub(crate) fn configure(&mut self, g: f32, q: f32) {
        self.g = g;
        self.r = 1.0 / q;
        self.h = 1.0 / (1.0 + self.r * g + g * g);
    }

    pub(crate) fn tick(&mut self, input: f32) -> (f32, f32) {
        let hp = (input - self.r * self.state1 - self.g * self.state1 - self.state2) * self.h;
        let bp = self.g * hp + self.state1;
        self.state1 = self.g * hp + bp;
        let lp = self.g * bp + self.state2;
        self.state2 = self.g * bp + lp;
        (bp, lp)
    }
}
