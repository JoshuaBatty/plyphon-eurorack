//! Fixed-point digital oscillators. The firmware pitch tables use 96 kHz and
//! 128 steps per semitone. Scale their phase increments to the output clock.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

pub(super) const FM: u32 = 2;
const FEEDBACK_FM: u32 = 3;
const CHAOTIC_FM: u32 = 4;
pub(super) const TRIPLE_RING: u32 = 5;
const TOY: u32 = 6;

pub(super) const SINE: &[u8; 514] = include_bytes!("tables/sine.i16le");
pub(super) const DRIVE: &[u8; 514] = include_bytes!("tables/overdrive.i16le");
const RATIOS: &[u8; 258] = include_bytes!("tables/fm-ratios.u16le");
const INCREMENTS: &[u8; 388] = include_bytes!("tables/increments.u32le");

pub(super) fn word(table: &[u8], i: usize) -> i32 {
    i16::from_le_bytes([table[2 * i], table[2 * i + 1]]) as i32
}

pub(super) fn unsigned_wave(table: &[u8], phase: u32) -> i32 {
    let index = (phase >> 24) as usize;
    let a = i32::from(word(table, index) as u16);
    let b = i32::from(word(table, index + 1) as u16);
    a + (((b - a) * ((phase >> 8) & 65535) as i32) >> 16)
}

pub(super) fn cutoff(pitch: i32) -> i32 {
    unsigned_wave(
        include_bytes!("tables/cutoff.u16le"),
        (pitch.clamp(0, 32767) as u32) << 17,
    )
}

pub(super) fn sine(phase: u32) -> i32 {
    let i = (phase >> 24) as usize;
    let a = word(SINE, i);
    a + (((word(SINE, i + 1) - a) * ((phase >> 8) & 65535) as i32) >> 16)
}

pub(super) fn increment(pitch: i32, rate: f64) -> u32 {
    let at = |i: usize| u32::from_le_bytes(INCREMENTS[i * 4..][..4].try_into().unwrap());
    let (value, shifts) = crate::dsp::octave_increment(pitch.min(16383), 128, at);
    (f64::from(value >> shifts) * (96000. / rate)) as u32
}

/// Maps the graph's frequency and two knobs to Braids' fixed-point controls.
pub(super) fn controls(ctx: &ProcessCtx<'_>) -> (i32, i32, i32) {
    let hz = ctx.ins.control(0).clamp(8., 16000.);
    let pitch = ((69. + 12. * (hz / 440.).log2()) * 128.).round() as i32;
    let knob = |i| (ctx.ins.control(i).clamp(0., 1.) * 32767.).round() as i32;
    (pitch, knob(1), knob(2))
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Digital {
    phase: u32,
    modulator: [u32; 2],
    previous_sample: i32,
    previous_timbre: i32,
    target_timbre: i32,
    timbre_frame: i32,
    decimation_counter: u32,
    held: u32,
}

impl Digital {
    pub(super) fn start_ring(&mut self) {
        self.phase = 1 << 30;
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>, model: u32, last_gate: &mut f32) {
        let (pitch, timbre, color) = controls(ctx);
        let rate = ctx.audio.sample_rate;
        let settings = Settings::new(pitch, timbre, color, rate);
        let sync = ctx.ins.audio(4);
        let sync_dc = ctx.ins.control(4);
        let output = ctx.outs.audio(0);
        for (i, sample) in output.iter_mut().enumerate() {
            let gate = sync.get(i).copied().unwrap_or(sync_dc);
            let reset = gate > 0. && *last_gate <= 0.;
            *last_gate = gate;
            *sample = self.tick(model, reset, settings) as f32 / 32768.;
        }
    }

    pub(super) fn tick(&mut self, model: u32, reset: bool, settings: Settings) -> i32 {
        let Settings {
            carrier,
            interval,
            mod_increment,
            attenuation,
            ring_increments,
            decimation,
            timbre,
            color,
        } = settings;
        if model == TOY {
            if reset {
                self.phase = 0;
            }
            let mut filtered = 0;
            for tap in [10530, 14751, 16384, 14751] {
                self.phase = self.phase.wrapping_add(carrier >> 2);
                if self.decimation_counter >= decimation {
                    let mask = (color >> 8) as u32;
                    self.held = ((((self.phase >> 24) ^ (mask << 1)) & !mask) + (mask >> 1)) & 255;
                    self.decimation_counter = 0;
                }
                filtered += tap * self.held;
                self.decimation_counter += 1;
            }
            return (filtered >> 8) as i32 - 28208;
        }
        self.phase = self.phase.wrapping_add(carrier);
        if reset {
            self.phase = 0;
            self.modulator = [0; 2];
        }
        if model == TRIPLE_RING {
            for (phase, increment) in self.modulator.iter_mut().zip(ring_increments) {
                *phase = phase.wrapping_add(increment);
            }
            let product = (sine(self.phase) * sine(self.modulator[0])) >> 16;
            let index = (((product * sine(self.modulator[1])) >> 16) + 32768) as usize;
            let a = word(DRIVE, index >> 8);
            a + (((word(DRIVE, (index >> 8) + 1) - a) * (index & 255) as i32) >> 8)
        } else {
            // Interpolate the index on the firmware's 24-sample control clock.
            if self.timbre_frame == 0 {
                self.previous_timbre = self.target_timbre;
                self.target_timbre = timbre;
            }
            self.timbre_frame += 1;
            let fraction = self.timbre_frame * (32767 / interval);
            if self.timbre_frame >= interval {
                self.timbre_frame = 0;
            }
            let depth = self.previous_timbre
                + (((self.target_timbre - self.previous_timbre) * fraction) >> 15);
            if model != CHAOTIC_FM {
                self.modulator[0] = self.modulator[0].wrapping_add(mod_increment);
            }
            let pm = match model {
                FM => (sine(self.modulator[0]) * depth).wrapping_shl(2),
                FEEDBACK_FM => {
                    let feedback =
                        self.modulator[0].wrapping_add((self.previous_sample << 14) as u32);
                    (sine(feedback) * ((depth * attenuation) >> 15)).wrapping_shl(1)
                }
                _ => (sine(self.modulator[0]) * depth).wrapping_shl(1),
            };
            let value = sine(self.phase.wrapping_add(pm as u32));
            self.previous_sample = value;
            if model == CHAOTIC_FM {
                let feedback = (129 + (value >> 9)) as u32;
                self.modulator[0] = self.modulator[0].wrapping_add((mod_increment >> 8) * feedback);
            }
            value
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Settings {
    carrier: u32,
    interval: i32,
    mod_increment: u32,
    attenuation: i32,
    ring_increments: [u32; 2],
    decimation: u32,
    timbre: i32,
    color: i32,
}
impl Settings {
    pub(super) fn new(pitch: i32, timbre: i32, color: i32, rate: f64) -> Self {
        let carrier = increment(pitch, rate);
        let interval = (24. * rate / 96000.).round().max(1.) as i32;
        let ratio_index = (color >> 8) as usize;
        let a = word(RATIOS, ratio_index);
        let ratio = a + (((word(RATIOS, ratio_index + 1) - a) * (color & 255)) >> 8);
        let offset = (ratio - 16384) >> 1;
        let mod_increment = increment(pitch + 1536 + offset, rate) >> 1;
        let attenuation = (32767 - 4 * (pitch - 72 * 128 + offset)).clamp(0, 32767);
        let ring_increments = [timbre, color].map(|p| increment(pitch + ((p - 16384) >> 2), rate));
        let decimation = (f64::from(512 - (timbre >> 6)) * rate / 96000.)
            .round()
            .max(1.) as u32;
        Self {
            carrier,
            interval,
            mod_increment,
            attenuation,
            ring_increments,
            decimation,
            timbre,
            color,
        }
    }
}
