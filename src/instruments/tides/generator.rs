//! Fixed-point Tides control and audio function generators.
use super::{attenuation, audio::Audio, cutoff, OutputStage, NATIVE_RATE};
use crate::dsp::{held_sample_width, inlet};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const SHAPES: &[u8; 12 * 2049 * 2] = include_bytes!("tables/shapes.i16le");
const SLOPE: &[u8; 257 * 2] = include_bytes!("tables/slope.u16le");
const INCREMENTS: &[u8; 97 * 4] = include_bytes!("tables/increments.u32le");
const RATIOS: [(u32, u32); 12] = [
    (1, 1),
    (5, 4),
    (4, 3),
    (3, 2),
    (5, 3),
    (2, 1),
    (3, 1),
    (4, 1),
    (6, 1),
    (8, 1),
    (12, 1),
    (16, 1),
];
pub(super) const TIMEOUT: u32 = 8 * 48000;

fn increment_at(i: usize) -> u32 {
    u32::from_le_bytes(INCREMENTS[i * 4..i * 4 + 4].try_into().unwrap())
}
fn increment(pitch: i32) -> u32 {
    let oct = 12 * 128;
    let p = pitch.rem_euclid(oct) as usize;
    let a = increment_at(p >> 4);
    let word = a + (((increment_at((p >> 4) + 1) - a) * (p as u32 & 15)) >> 4);
    let octave = pitch.div_euclid(oct);
    if octave < 0 {
        word >> -octave
    } else {
        word << octave
    }
}
fn pitch_of(increment: u32) -> i32 {
    let mut inc = increment.max(1);
    let mut pitch = 0;
    while inc > increment_at(95) {
        inc >>= 1;
        pitch += 1536;
    }
    while inc < increment_at(0) {
        inc <<= 1;
        pitch -= 1536;
    }
    let mut i = 0;
    while increment_at(i) < inc {
        i += 1;
    }
    pitch + (i as i32) * 16
}

pub(super) fn shape(index: usize, phase: u16, mix: u16) -> i32 {
    let read = |row: usize| {
        let i = (row * 2049 + usize::from(phase >> 5)) * 2;
        let a = i32::from(i16::from_le_bytes([SHAPES[i], SHAPES[i + 1]]));
        let b = i32::from(i16::from_le_bytes([SHAPES[i + 2], SHAPES[i + 3]]));
        a + (((b - a) * i32::from(phase & 31)) >> 5)
    };
    let a = read(index);
    a + ((read(index + 1) - a).wrapping_mul(i32::from(mix)) >> 16)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Predictor {
    history: [i32; 32],
    error: [i32; 9],
    prediction: [i32; 9],
    index: u32,
}
impl Predictor {
    fn predict(&mut self, duration: u32) -> u32 {
        let period = duration as i32;
        let index = self.index as usize;
        self.history[index] = period;
        let mut best = 0;
        for i in 0..9 {
            let delta = (self.prediction[i] - period).abs() - self.error[i];
            self.error[i] += delta >> if delta > 0 { 1 } else { 3 };
            self.prediction[i] = if i == 0 {
                (period + self.prediction[i]) >> 1
            } else {
                self.history[(index + 33 - i) % 32]
            };
            if self.error[i] < self.error[best] {
                best = i;
            }
        }
        self.index = (self.index + 1) % 32;
        self.prediction[best].max(1) as u32
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Generator {
    filter: OutputStage,
    predictor: Predictor,
    audio: Audio,
    phase: u32,
    increment: u32,
    smoothed_slope: i32,
    running: u32,
    wrapped: u32,
    eor: u32,
    sync_counter: u32,
    gate: u32,
    clock: u32,
    trigger: u32,
    tick_clock: u32,
    mode: u32,
    synced: u32,
    substep: u32,
    coefficient: i32,
    balance: i32,
    flags: [u32; 2],
    audio_range: u32,
    padding: u32,
}
struct Controls {
    audio: bool,
    mode: u32,
    pitch: i32,
    slope: i32,
    shape: i32,
    smooth: i32,
    sync: bool,
    ratio: (u32, u32),
}

impl Generator {
    fn tick(&mut self, c: &Controls) {
        if self.substep == 0 {
            let pitch = if c.sync {
                let pitch = pitch_of(self.increment);
                if c.audio {
                    pitch.clamp(0, 120 << 7)
                } else {
                    pitch
                }
            } else {
                let pitch = if c.audio {
                    c.pitch.clamp(0, 120 << 7)
                } else {
                    c.pitch
                };
                self.increment = increment(pitch);
                self.audio.target = self.increment;
                self.audio.local_increment = self.increment;
                pitch
            };
            self.coefficient = cutoff(pitch, c.smooth);
            let drive = if c.audio {
                let drive = attenuation(pitch, c.slope, c.shape, c.smooth.max(0));
                self.audio.shape = (((c.shape * drive) >> 15) + 32768) as u32;
                let peak = ((c.slope + 32768) as u32) << 16;
                self.audio.peak = peak.saturating_sub(self.increment).max(self.increment);
                drive
            } else {
                32767
            };
            self.balance = (c.smooth.max(0) * drive) >> 15;
        }
        self.substep = (self.substep + 1) % 16;
        self.sync_counter = self.sync_counter.saturating_add(1);
        if self.trigger != 0 {
            self.phase = 0;
            self.running = 1;
        } else if c.mode != 2 && self.wrapped != 0 {
            self.running = 0;
            self.phase = 0;
        }
        if c.audio {
            if c.sync {
                self.increment = self.audio.lock(
                    self.tick_clock != 0,
                    &mut self.sync_counter,
                    c.ratio,
                    self.phase,
                );
            }
            let sustained = c.mode == 3 && self.phase >= (1 << 31) && self.gate != 0;
            if sustained {
                self.phase = 1 << 31;
            }
            let [u, b] = self.audio.render(self.phase, self.increment);
            let eoa = self.phase >= self.audio.peak || self.running == 0;
            self.output(c.mode, sustained, eoa, u, b);
            return;
        }
        if c.sync && self.tick_clock != 0 {
            if self.sync_counter >= TIMEOUT {
                self.phase = 0;
            } else {
                let period = if self.sync_counter < 480 {
                    self.sync_counter
                } else {
                    self.predictor.predict(self.sync_counter)
                };
                self.increment = (u64::from(c.ratio.0) * u64::from(u32::MAX / (period * c.ratio.1)))
                    .min(0x20000000) as u32;
            }
            self.sync_counter = 0;
        }
        self.smoothed_slope += (c.slope - self.smoothed_slope) >> 4;
        let position = (self.smoothed_slope + 32768) as usize;
        let read = |i: usize| i32::from(u16::from_le_bytes([SLOPE[2 * i], SLOPE[2 * i + 1]]));
        let a = read(position >> 8);
        let offset =
            (a + (((read((position >> 8) + 1) - a) * (position as i32 & 255)) >> 8)) as u32;
        let (fall, rise) = if offset <= 1 {
            (32768 << 12, 1 << 11)
        } else {
            ((32768 << 12) / offset, (32768 << 12) / (65536 - offset))
        };
        let peak = offset << 16;
        let sustained = c.mode == 3 && self.phase >= peak && self.gate != 0;
        let warped = if sustained {
            self.phase = peak.wrapping_add(1);
            1 << 31
        } else if self.phase <= peak {
            (self.phase >> 12).wrapping_mul(fall)
        } else {
            ((self.phase - peak) >> 12)
                .wrapping_mul(rise)
                .wrapping_add(1 << 31)
        };
        let sh = ((c.shape + 32768) as u16 >> 2) * 3;
        let row = 5 + usize::from(sh >> 13);
        let u = shape(row, (warped >> 16) as u16, sh << 3);
        let mut b = shape(row, (warped >> 15) as u16, sh << 3);
        if warped >= (1 << 31) {
            b = i32::from((b as i16).wrapping_neg());
        }
        let adjusted = peak.saturating_sub(self.increment).max(self.increment);
        let looped = c.mode == 2 && self.wrapped != 0;
        let mut eoa = self.phase >= adjusted || self.running == 0 || sustained || peak == 0;
        if (sustained || peak == 0) && (self.trigger != 0 || looped) {
            eoa = false;
        }
        self.output(c.mode, sustained, eoa, u as u16 as i32, b);
    }

    fn output(&mut self, mode: u32, sustained: bool, eoa: bool, u: i32, b: i32) {
        let gain = 2048 + ((self.balance * (32767 - 1024)) >> 14);
        self.filter
            .apply(u, b, self.coefficient, gain, self.balance);
        let looped = mode == 2 && self.wrapped != 0;
        if self.running == 0 || looped {
            self.eor = if self.increment < 44739242 { 48 } else { 1 };
        }
        self.flags = [u32::from(eoa), u32::from(self.eor > 0)];
        self.eor = self.eor.saturating_sub(1);
        if self.audio_range == 0 {
            self.wrapped = 0;
        }
        if self.running != 0 && !sustained {
            self.phase = self.phase.wrapping_add(self.increment);
            self.wrapped = u32::from(self.phase < self.increment);
        }
        self.trigger = 0;
        self.tick_clock = 0;
    }
}

impl Unit for Generator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        for i in 0..4 {
            ctx.outs.audio(i).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(6) as u32;
        if mode == 0 {
            self.mode = 0;
            return self.init(ctx);
        }
        if self.mode == 0 {
            *self = Self {
                sync_counter: TIMEOUT,
                increment: 9448928,
                audio: Audio::start(9448928),
                ..Self::zeroed()
            };
        }
        let audio = ctx.ins.len() > 9 && ctx.ins.control(9) > 0.;
        if self.audio_range != u32::from(audio) {
            self.substep = 0;
            self.filter.unipolar.fill(0);
            self.filter.bipolar.fill(0);
            self.audio_range = u32::from(audio);
        }
        if mode == 2 {
            self.running = 1;
        }
        self.mode = mode;
        let sync = ctx.ins.control(7) > 0.;
        if self.synced != u32::from(sync) {
            self.predictor = Predictor::zeroed();
            self.audio.reset_divider();
            self.synced = u32::from(sync);
        }
        let index = (ctx.ins.control(8) as i32).clamp(-11, 11);
        let (p, q) = RATIOS[index.unsigned_abs() as usize];
        let knob =
            |i| ((ctx.ins.control(i).clamp(0., 1.) * 65536.).round() as i32 - 32768).min(32767);
        let c = Controls {
            audio,
            mode,
            pitch: ((69. + 12. * (f64::from(ctx.ins.control(2).clamp(0.02, 4000.)) / 440.).log2())
                * 128.)
                .round() as i32,
            slope: knob(3),
            shape: knob(4),
            smooth: knob(5),
            sync,
            ratio: if index < 0 { (q, p) } else { (p, q) },
        };
        for i in 0..ctx.outs.audio(0).len() {
            let gate = u32::from(inlet(ctx, 0, i) > 0.);
            let clock = u32::from(inlet(ctx, 1, i) > 0.);
            self.trigger |= gate & (1 - self.gate);
            self.tick_clock |= clock & (1 - self.clock);
            self.gate = gate;
            self.clock = clock;
            let mut left = NATIVE_RATE;
            let mut sum = [0.; 2];
            while left > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.filter.remaining, ctx.audio.sample_rate, &mut left);
                if tick {
                    self.tick(&c);
                }
                for (sum, word) in sum.iter_mut().zip(self.filter.held) {
                    *sum += f64::from(word) * width;
                }
            }
            ctx.outs.audio(0)[i] = (sum[0] / (NATIVE_RATE * 65535.)) as f32;
            ctx.outs.audio(1)[i] = (sum[1] / (NATIVE_RATE * 32768.)) as f32;
            ctx.outs.audio(2)[i] = self.flags[0] as f32;
            ctx.outs.audio(3)[i] = self.flags[1] as f32;
        }
        DoneAction::Nothing
    }
}
