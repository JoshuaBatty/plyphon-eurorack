//! Digital oscillators running at Braids' 96 kHz sample and 4 kHz control rates.

use super::digital::{controls, increment, sine};
use super::radio;
use super::waveline;
use super::{analog_voice, formants, saws};
use super::{drums, noise, struck};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const RATE: f64 = 96_000.;
const BLOCK: u32 = 24;
const FIRST_FILTER: u32 = 8;
pub(super) const LAST: u32 = 43;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Synthesis {
    remaining: f64,
    frame: u32,
    pitch: i32,
    carrier: u32,
    phase: u32,
    timbre: i32,
    color: i32,
    pending: u32,
    output: i32,
    filter: DigitalFilter,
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
    _padding: u32,
}

impl Synthesis {
    pub(super) fn start(&mut self) {
        self.strike = 1;
        self.percussion_seed = 33;
        self.formants.start();
        self.radio.start();
        self.noise.start();
        self.waveline.start();
        self.saws.start();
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
                        self.pitch = if !(analog_voice::FIRST..formants::FIRST).contains(&model)
                            && self.pitch > 90 * 128
                            && pitch > 90 * 128
                        {
                            (self.pitch + pitch) >> 1
                        } else {
                            pitch
                        };
                        self.carrier = increment(self.pitch, RATE);
                        self.timbre = timbre;
                        self.color = color;
                        if model >= drums::KICK {
                            self.drums
                                .update(model, self.pitch, timbre, color, self.strike != 0);
                            self.strike = 0;
                        } else if model >= struck::BELL {
                            self.struck.update(
                                model == struck::BELL,
                                self.pitch,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= radio::FIRST {
                            self.radio.update(
                                model,
                                self.pitch,
                                self.carrier,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= noise::FIRST {
                            self.noise.update(
                                model,
                                self.pitch,
                                self.carrier,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= waveline::FIRST {
                            self.waveline.update(
                                model,
                                self.pitch,
                                self.carrier,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= saws::FIRST {
                            self.saws.update(
                                model,
                                self.pitch,
                                pitch,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= formants::FIRST {
                            self.formants.update(
                                model,
                                self.carrier,
                                timbre,
                                color,
                                self.strike != 0,
                            );
                            self.strike = 0;
                        } else if model >= analog_voice::FIRST {
                            self.analog
                                .update(model, self.pitch, self.timbre, self.color);
                        } else {
                            self.filter.update(self.pitch, self.timbre);
                        }
                    }
                    self.output = if model >= drums::KICK {
                        self.drums
                            .tick(model, self.frame, &mut self.percussion_seed)
                    } else if model >= struck::BELL {
                        self.struck.tick(
                            model == struck::BELL,
                            self.frame,
                            &mut self.percussion_seed,
                        )
                    } else if model >= radio::FIRST {
                        self.radio.tick(model)
                    } else if model >= noise::FIRST {
                        self.noise.tick(model, self.frame, self.pending != 0)
                    } else if model >= waveline::FIRST {
                        self.waveline.tick(model, self.frame, self.pending != 0)
                    } else if model >= saws::FIRST {
                        self.saws.tick(model, self.frame, self.pending != 0)
                    } else if model >= formants::FIRST {
                        self.formants.tick(model, self.frame, self.pending != 0)
                    } else if model >= analog_voice::FIRST {
                        self.analog.tick(model, self.frame, self.pending as u8)
                    } else {
                        self.phase = self.phase.wrapping_add(self.carrier);
                        self.filter.tick(
                            &mut self.phase,
                            self.carrier,
                            model - FIRST_FILTER,
                            self.color,
                            self.pending != 0,
                        )
                    };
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
