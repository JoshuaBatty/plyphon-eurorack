//! Two-integrator state-variable filter used by resonant voices.

use bytemuck::{Pod, Zeroable};

/// The stmlib low-cutoff approximation for frequencies in cycles per sample.
pub(crate) fn dirty_tangent(f: f32) -> f32 {
    let pi = std::f64::consts::PI;
    let a = (f64::from(0.3736f32) * pi * pi * pi) as f32;
    f * (std::f32::consts::PI + a * f * f)
}
/// The stmlib fast audio-rate approximation for frequencies in cycles per sample.
pub(crate) fn fast_tangent(f: f32) -> f32 {
    let pi = std::f64::consts::PI;
    let a = (f64::from(0.326f32) * pi * pi * pi) as f32;
    let b = (f64::from(0.1823f32) * pi * pi * pi * pi * pi) as f32;
    let f2 = f * f;
    f * (std::f32::consts::PI + f2 * (a + b * f2))
}

/// The stmlib accurate tangent approximation for a cutoff in cycles per sample.
pub(crate) fn accurate_tangent(f: f32) -> f32 {
    let x = std::f32::consts::PI * f;
    let z = x * x;
    x * (1.
        + z * (0.3333314
            + z * (0.1333924 + z * (0.05337406 + z * (0.002900525 + z * 0.009516809)))))
}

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
        let r = 1.0 / q;
        self.coefficients(g, r, 1.0 / (1.0 + r * g + g * g));
    }

    pub(crate) fn coefficients(&mut self, g: f32, r: f32, h: f32) {
        self.g = g;
        self.r = r;
        self.h = h;
    }

    pub(crate) fn tick(&mut self, input: f32) -> (f32, f32) {
        let (_, bp, lp) = self.multimode(input);
        (bp, lp)
    }

    /// Returns high-pass, band-pass and low-pass outputs from one filter step.
    pub(crate) fn multimode(&mut self, input: f32) -> (f32, f32, f32) {
        let hp = (input - self.r * self.state1 - self.g * self.state1 - self.state2) * self.h;
        let bp = self.g * hp + self.state1;
        self.state1 = self.g * hp + bp;
        let lp = self.g * bp + self.state2;
        self.state2 = self.g * bp + lp;
        (hp, bp, lp)
    }
}
