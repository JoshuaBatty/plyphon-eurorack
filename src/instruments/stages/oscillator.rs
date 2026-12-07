//! Tapped LFO and phase-locked, band-limited oscillator.
use crate::dsp::{inlet, ramp_extractor::RampExtractor, table};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const RATIOS: [(f32, u32); 7] = [
    (0.249999, 4),
    (0.333333, 3),
    (0.499999, 2),
    (0.999999, 1),
    (1.999999, 1),
    (2.999999, 1),
    (3.999999, 1),
];
const SINE: &[u8; 1281 * 4] = include_bytes!("tables/sine.f32le");

fn shape_lfo(shape: f32, input: f32) -> [f32; 2] {
    let centered = shape - 0.5;
    let shape = 2. + 9.999999 * centered / (1. + 3. * centered.abs());
    let slope = (shape * 0.5).min(0.5);
    let width = (shape - 3.).max(0.);
    let sine_amount = (if shape < 2. { shape - 1. } else { 3. - shape }).max(0.);
    let plateau = 0.5 * (1. - width);
    let mut phase = input + width * 0.25;
    if phase > 1. {
        phase -= 1.;
    }
    let tri = if phase < slope {
        slope.recip() * phase
    } else {
        1. - (phase - slope) * (1. - slope).recip()
    };
    let tri = (tri - 0.5).clamp(-plateau, plateau) * plateau.recip();
    let sine = table(SINE, ((phase + 0.75) * 1024.) % 1024.);
    [
        0.5 * (tri + (sine - tri) * sine_amount) + 0.5,
        f32::from(phase < 0.5),
    ]
}

fn integrated(t: f32) -> f32 {
    let a = 0.5 * t;
    let b = a * a;
    0.1875 - a + 1.5 * b - b * b
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Oscillator {
    clock: RampExtractor,
    gates: [u32; 8],
    buffer: [[f32; 2]; 8],
    index: u32,
    phase: f32,
    next: f32,
    high: u32,
    blink: f32,
    function: u32,
    ratio: u32,
}

impl Oscillator {
    fn oscillator(&mut self, frequency: f32, shape: f32) -> f32 {
        let width = (0.5 + (shape - 0.66) * 1.46)
            .clamp(0.5, 0.995)
            .clamp(2. * frequency, 1. - 2. * frequency);
        let square = ((shape * 1.5).min(1.) - 0.5).max(0.) * 2.;
        let triangle = (1. - (shape * 1.5).min(1.) * 2.).max(0.);
        let up = width.recip();
        let down = (1. - width).recip();
        let mut sample = self.next;
        self.next = 0.;
        self.phase += frequency;
        let wrap = self.phase >= 1.;
        if self.high == 0 && self.phase >= width || wrap {
            let (t, jump, slope) = if self.high == 0 && self.phase >= width {
                self.high = 1;
                (
                    (self.phase - width) / frequency,
                    square,
                    -((up + down) * frequency * triangle),
                )
            } else {
                self.phase -= 1.;
                self.high = 0;
                (
                    self.phase / frequency,
                    -(1. - triangle),
                    (up + down) * frequency * triangle,
                )
            };
            sample += jump * (0.5 * t * t);
            self.next -= jump * (0.5 * (1. - t) * (1. - t));
            sample += slope * integrated(1. - t);
            self.next += slope * integrated(t);
        }
        let mut naive = self.phase;
        naive += (f32::from(self.phase >= width) - naive) * square;
        let tri = if self.phase < width {
            self.phase * up
        } else {
            1. - (self.phase - width) * down
        };
        naive += (tri - naive) * triangle;
        self.next += naive;
        (2. * sample - 1.) * 5. / 8.
    }

    fn process_group(&mut self, audio: bool, rate: f32, knob: f32, shape: f32) {
        let scaled = knob * 1.03 * 7. - 0.5;
        self.ratio = ((scaled
            + if scaled > self.ratio as f32 {
                -0.025
            } else {
                0.025
            }
            + 0.5) as u32)
            .min(6);
        let ratio = RATIOS[self.ratio as usize];
        let mut ramp = [0.; 8];
        let f = self
            .clock
            .process(rate, 1000., audio, false, ratio, &self.gates, &mut ramp);
        if audio {
            let x = f / ratio.0 * rate / 261.62555;
            let bits = x.to_bits();
            let mantissa = f32::from_bits((bits & !(255 << 23)) | (127 << 23));
            let distance = (((bits >> 23) & 255) as f32 - 128.
                + ((-0.34484843 * mantissa + 2.0246658) * mantissa - 0.6748776))
                .fract();
            let d = 2. * (distance - distance.round()).abs();
            self.blink = (self.blink + 8. * (16. * d * (2. - d) + 0.125) / rate).fract();
            for i in 0..8 {
                self.buffer[i] = [self.oscillator(f, shape), f32::from(self.blink < 0.5)];
            }
        } else {
            self.buffer = ramp.map(|p| shape_lfo(shape, p));
        }
    }
}

impl Unit for Oscillator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for lane in 0..2 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(3) as u32;
        if mode != self.function {
            *self = Self {
                function: mode,
                ..Self::zeroed()
            };
            self.clock.reset(ctx.audio.sample_rate as f32);
        }
        if !(4..=5).contains(&mode) {
            return self.init(ctx);
        }
        let ratio = ctx.ins.control(1).clamp(0., 1.);
        let shape = ctx.ins.control(2).clamp(0., 1.);
        for i in 0..ctx.outs.audio(0).len() {
            let pos = self.index as usize;
            self.gates[pos] = u32::from(inlet(ctx, 0, i) > 0.);
            for lane in 0..2 {
                ctx.outs.audio(lane)[i] = self.buffer[pos][lane];
            }
            self.index = (self.index + 1) % 8;
            if self.index == 0 {
                self.process_group(mode == 5, ctx.audio.sample_rate as f32, ratio, shape);
            }
        }
        DoneAction::Nothing
    }
}
