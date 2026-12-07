//! Digital oscillators running at Braids' 96 kHz sample and 4 kHz control rates.

use super::digital::{controls, increment, sine};
use super::{analog_voice, drums, formants, noise, radio, saws, struck, waveguides, waveline};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const RATE: f64 = 96_000.;
const BLOCK: u32 = 24;
const FIRST_FILTER: u32 = 8;
pub(super) const LAST: u32 = 47;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Synthesis {
    remaining: f64,
    frame: u32,
    pitch: i32,
    carrier: u32,
    phase: u32,
    color: i32,
    pending: u32,
    output: i32,
    filter: DigitalFilter,
    guides: waveguides::Waveguides,
    drums: drums::Drums,
    struck: struck::Struck,
    percussion_seed: u32,
    radio: radio::Radio,
    noise: noise::Noise,
    waveline: waveline::WaveLine,
    analog: analog_voice::Voice,
    formants: formants::Formants,
    saws: saws::Saws,
    last_strike: f32,
    strike: u32,
}

impl Synthesis {
    pub(super) fn start(&mut self) {
        self.strike = 1;
        self.percussion_seed = 33;
        self.formants.start();
        self.guides.start();
        self.radio.start();
        self.noise.start();
        self.waveline.start();
        self.saws.start();
    }

    fn update_model(
        &mut self,
        model: u32,
        raw_pitch: i32,
        timbre: i32,
        color: i32,
        line: &mut [i16],
    ) {
        let analog = (analog_voice::FIRST..formants::FIRST).contains(&model);
        self.pitch = if !analog && self.pitch > 90 * 128 && raw_pitch > 90 * 128 {
            (self.pitch + raw_pitch) >> 1
        } else {
            raw_pitch
        };
        self.carrier = increment(self.pitch, RATE);
        self.color = color;
        let pitch = self.pitch;
        let carrier = self.carrier;
        let strike = self.strike != 0;
        self.strike = 0;
        match model {
            waveguides::FIRST.. => {
                self.guides
                    .update(line, model, pitch, carrier, [timbre, color], strike)
            }
            drums::KICK.. => self.drums.update(model, pitch, timbre, color, strike),
            struck::BELL.. => {
                self.struck
                    .update(model == struck::BELL, pitch, timbre, color, strike)
            }
            radio::FIRST.. => self
                .radio
                .update(model, pitch, carrier, timbre, color, strike),
            noise::FIRST.. => self
                .noise
                .update(model, pitch, carrier, timbre, color, strike),
            waveline::FIRST.. => self
                .waveline
                .update(model, pitch, carrier, timbre, color, strike),
            saws::FIRST.. => self
                .saws
                .update(model, pitch, raw_pitch, timbre, color, strike),
            formants::FIRST.. => self.formants.update(model, carrier, timbre, color, strike),
            analog_voice::FIRST.. => self.analog.update(model, pitch, timbre, color),
            _ => self.filter.update(pitch, timbre),
        }
    }

    fn sample(&mut self, model: u32, line: &mut [i16]) -> i32 {
        let frame = self.frame;
        let sync = self.pending != 0;
        match model {
            waveguides::FIRST.. => self.guides.tick(line, model, frame),
            drums::KICK.. => self.drums.tick(model, frame, &mut self.percussion_seed),
            struck::BELL.. => {
                self.struck
                    .tick(model == struck::BELL, frame, &mut self.percussion_seed)
            }
            radio::FIRST.. => self.radio.tick(model),
            noise::FIRST.. => self.noise.tick(model, frame, sync),
            waveline::FIRST.. => self.waveline.tick(model, frame, sync),
            saws::FIRST.. => self.saws.tick(model, frame, sync, line),
            formants::FIRST.. => self.formants.tick(model, frame, sync),
            analog_voice::FIRST.. => self.analog.tick(model, frame, u8::from(sync)),
            _ => {
                self.phase = self.phase.wrapping_add(self.carrier);
                self.filter.tick(
                    &mut self.phase,
                    self.carrier,
                    model - FIRST_FILTER,
                    self.color,
                    sync,
                )
            }
        }
    }

    pub(super) fn native(
        &mut self,
        model: u32,
        frame: u32,
        controls: (i32, i32, i32),
        sync: bool,
        strike: bool,
        line: &mut [i16],
    ) -> i32 {
        self.frame = frame;
        if frame == 0 {
            self.strike |= u32::from(strike);
            self.update_model(model, controls.0, controls.1, controls.2, line);
        }
        self.pending = u32::from(sync);
        self.sample(model, line)
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>, last_gate: &mut f32, model: u32) {
        let (pitch, timbre, color) = controls(ctx);
        let rate = ctx.audio.sample_rate.max(1.);
        let dc = ctx.ins.control(4);
        let sync = ctx.ins.audio(4);
        let strike = if ctx.ins.len() > 5 {
            ctx.ins.audio(5)
        } else {
            &[]
        };
        let strike_dc = if ctx.ins.len() > 5 {
            ctx.ins.control(5)
        } else {
            0.
        };
        let line = ctx.aux.cast_mut::<i16>();
        for (i, out) in ctx.outs.audio(0).iter_mut().enumerate() {
            let gate = sync.get(i).copied().unwrap_or(dc);
            self.pending |= u32::from(gate > 0. && *last_gate <= 0.);
            *last_gate = gate;
            let trigger = strike.get(i).copied().unwrap_or(strike_dc);
            self.strike |= u32::from(trigger > 0. && self.last_strike <= 0.);
            self.last_strike = trigger;
            let mut left = RATE;
            let mut sum = 0.;
            while left > 0. {
                let (tick, width) =
                    crate::dsp::held_sample_width(&mut self.remaining, rate, &mut left);
                if tick {
                    if self.frame == 0 {
                        self.update_model(model, pitch, timbre, color, line);
                    }
                    self.output = self.sample(model, line);
                    self.pending = 0;
                    self.frame = (self.frame + 1) % BLOCK;
                }
                sum += width * f64::from(self.output);
            }
            *out = (sum / (RATE * 32768.)) as f32;
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct DigitalFilter {
    phase: u32,
    square_phase: u32,
    increment: u32,
    step: u32,
    integrator: i32,
    polarity: u32,
}

impl DigitalFilter {
    fn update(&mut self, pitch: i32, timbre: i32) {
        let shifted = (pitch + ((timbre - 2048) >> 1)) as i16;
        let target = increment(i32::from(shifted), RATE);
        self.step = if self.increment < target {
            (target - self.increment) / BLOCK
        } else {
            !((self.increment - target) / BLOCK)
        };
    }

    fn tick(&mut self, phase: &mut u32, carrier: u32, mode: u32, color: i32, sync: bool) -> i32 {
        const RESET: [u32; 4] = [0, 1 << 31, 1 << 30, 1 << 31];
        self.increment = self.increment.wrapping_add(self.step);
        self.phase = self.phase.wrapping_add(self.increment);
        if sync {
            self.polarity = 1;
            *phase = 0;
            self.phase = 0;
            self.square_phase = 0;
            self.integrator = 0;
        }
        self.square_phase = self.square_phase.wrapping_add(self.increment);
        if *phase < carrier {
            self.phase = RESET[mode as usize];
        }
        if (*phase << 1) < (carrier << 1) {
            self.polarity ^= 1;
            self.square_phase = RESET[(mode as usize & 1) + 2];
        }
        let saw = (!(*phase >> 16) & 65535) as i32;
        let double = (!(*phase >> 15) & 65535) as i32;
        let triangle =
            (((*phase >> 15) ^ if *phase >= 1 << 31 { 65535 } else { 0 }) & 65535) as i32;
        let window = if color < 16384 { saw } else { triangle };
        let mut pulse = (sine(self.square_phase) * double) >> 16;
        if self.polarity != 0 {
            pulse = -pulse;
        }
        let gain = (self.increment >> 14) as u16;
        self.integrator =
            (self.integrator + ((pulse * i32::from(gain)) >> 16)).clamp(-32767, 32767);
        let tone = sine(self.phase);
        let (a, b) = if mode & 2 != 0 {
            ((tone * window) >> 16, pulse)
        } else {
            let a = ((window.wrapping_mul(tone + 32768) >> 16) - 32768) as i16;
            let b = if mode == 1 {
                (pulse + self.integrator) >> 1
            } else {
                self.integrator
            };
            (i32::from(a), b)
        };
        let mix = i32::from((if color < 16384 { color } else { !color } << 2) as u16);
        (a * (65535 - mix) + b * mix) >> 16
    }
}
