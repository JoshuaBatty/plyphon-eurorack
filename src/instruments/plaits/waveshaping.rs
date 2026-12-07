//! Two band-limited slope oscillators, five transfer curves and two wavefolders.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const SHAPER: &[u8; 5 * 257 * 2] = include_bytes!("tables/shaper.i16le");
const FOLD: &[u8; 516 * 4] = include_bytes!("tables/fold.f32le");
const FOLD_2: &[u8; 516 * 4] = include_bytes!("tables/fold-2.f32le");

pub(super) fn integrated_blep(t: f32) -> f32 {
    let half = 0.5 * t;
    let square = half * half;
    0.1875 - half + 1.5 * square - square * square
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Slope {
    next: f32,
    rising: u32,
}

impl Slope {
    // Correct both samples touching a corner of the triangle.
    fn tick(&mut self, phase: f32, frequency: f32, width: f32) -> f32 {
        let up = 1. / width;
        let down = 1. / (1. - width);
        let change = (up + down) * frequency;
        let mut sample = self.next;
        self.next = 0.;
        if (self.rising != 0) != (phase < width) {
            let t = (phase - width) / frequency;
            sample -= integrated_blep(1. - t) * change;
            self.next -= integrated_blep(t) * change;
            self.rising = u32::from(phase < width);
        }
        let phase = if phase >= 1. {
            let t = (phase - 1.) / frequency;
            sample += integrated_blep(1. - t) * change;
            self.next += integrated_blep(t) * change;
            self.rising = 1;
            phase - 1.
        } else {
            phase
        };
        self.next += if self.rising != 0 {
            phase * up
        } else {
            1. - (phase - width) * down
        };
        2. * sample - 1.
    }
}

fn shape(curve: f32, slope: f32) -> f32 {
    let curve = curve.clamp(0., 1.) * 3.9999;
    let position = 127. * slope + 128.;
    let index = (position as i32 & 255) as usize;
    let lookup = |row: usize| {
        let offset = 2 * (row * 257 + index);
        let sample = |i| i16::from_le_bytes([SHAPER[i], SHAPER[i + 1]]) as f32 / 32768.;
        let a = sample(offset);
        a + (sample(offset + 2) - a) * position.fract()
    };
    let x = lookup(curve as usize);
    x + (lookup(curve as usize + 1) - x) * curve.fract()
}

fn fold(table: &[u8; 516 * 4], position: f32) -> f32 {
    let index = position * 512.;
    // One guard entry precedes the curve, two more follow it.
    let start = (index as usize).min(512);
    let points = std::array::from_fn(|i| {
        let offset = (start + i) * 4;
        f32::from_le_bytes(table[offset..offset + 4].try_into().unwrap())
    });
    crate::dsp::hermite(points, index.fract())
}

// Reduce drive and curve depth as their harmonics approach Nyquist.
fn tame(frequency: f32, richness: f32, order: f32) -> f32 {
    let limit = 0.5 / order;
    (1. - (frequency * richness - limit) / (0.5 - limit))
        .clamp(0., 1.)
        .powi(3)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Waveshaping {
    phase: f32,
    slopes: [Slope; 2],
    parameters: [f32; 5],
    step: [f32; 5],
    remaining: u32,
}

impl Waveshaping {
    pub(super) fn new() -> Self {
        Self {
            phase: 0.5,
            slopes: [Slope {
                next: 0.,
                rising: 1,
            }; 2],
            parameters: [0.001, 0.5, 0., 0., 0.],
            ..Self::zeroed()
        }
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>) {
        let rate = ctx.audio.sample_rate as f32;
        let hz = super::finite_control(ctx, 0, 220.).clamp(8., 16000.);
        let harmonics = super::finite_control(ctx, 1, 0.4).clamp(0., 1.);
        let timbre = super::finite_control(ctx, 2, 0.35).clamp(0., 1.);
        let morph = super::finite_control(ctx, 3, 0.5).clamp(0., 1.);
        if let Some((out, aux)) = ctx.outs.audio_pair(0, 1) {
            self.fill(rate, [hz, harmonics, timbre, morph], out, aux);
        }
    }

    pub(super) fn fill(
        &mut self,
        rate: f32,
        [hz, harmonics, timbre, morph]: [f32; 4],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let f0 = hz / rate;
        let frequency = f0.clamp(0.000001, 0.25);
        let width = (morph * 0.45 + 0.5).clamp(2. * frequency, 1. - 2. * frequency);
        let slope = 3. + (morph - 0.5).abs() * 5.;
        let depth = tame(f0, slope, 16.);
        let amount = (harmonics - 0.5).abs() * 2.;
        let drive = tame(f0, slope * (3. + amount * depth * 5.), 12.);
        let overtone = timbre * (2. - timbre);
        let target = [
            frequency,
            width,
            0.5 + (harmonics - 0.5) * depth,
            0.03 + 0.46 * timbre * drive,
            overtone * (2. - overtone),
        ];
        let interval = super::control_interval(rate);
        for (main, aux) in out.iter_mut().zip(aux) {
            if self.remaining == 0 {
                self.step =
                    std::array::from_fn(|i| (target[i] - self.parameters[i]) / interval as f32);
                self.remaining = interval;
            }
            self.remaining -= 1;
            for (v, delta) in self.parameters.iter_mut().zip(self.step) {
                *v += delta;
            }
            let [frequency, width, curve, drive, overtone] = self.parameters;
            self.phase += frequency;
            let slope = self.slopes[0].tick(self.phase, frequency, width);
            let triangle = self.slopes[1].tick(self.phase, frequency, 0.5);
            self.phase = self.phase.fract();
            let index = shape(curve, slope) * drive + 0.5;
            *main = fold(FOLD, index);
            let sine = crate::dsp::table(super::SINE, (triangle * 0.25 + 0.5) * 512.);
            *aux = sine + (-fold(FOLD_2, index) - sine) * overtone;
        }
    }
}
