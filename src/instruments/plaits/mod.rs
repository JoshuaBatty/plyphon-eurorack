//! Selectable macro oscillator engines with independent main and auxiliary outputs.

mod block;
mod harmonics;
mod low_pass_gate;
mod noise;
mod waveshaping;
mod wavetable;

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const RATIOS: &[u8; 130 * 4] = include_bytes!("tables/fm-ratios.f32le");
const SINE: &[u8; 641 * 4] = include_bytes!("tables/sine.f32le");
const FIR: [f32; 4] = [0.02442415, 0.09297315, 0.16712938, 0.21547332];
const TURN: f32 = 4294967296.0;
const HARDWARE_RATE: f64 = 47_872.34;

fn control_interval(rate: f32) -> u32 {
    (rate * (12. / HARDWARE_RATE as f32)).round().max(1.) as u32
}

fn finite_control(ctx: &ProcessCtx<'_>, port: usize, default: f32) -> f32 {
    let value = ctx.ins.control(port);
    if value.is_finite() {
        value
    } else {
        default
    }
}

/// Latches short pulses and delivers each rising edge four control ticks later.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Trigger {
    history: u32,
    pending: u16,
    high: u16,
}

impl Trigger {
    fn observe(&mut self, cv: f32) {
        if self.high == 0 && cv > 0.3 {
            self.pending = 1;
            self.high = 1;
        } else if cv < 0.1 {
            self.high = 0;
        }
    }

    fn tick(&mut self) -> bool {
        self.history = (self.history << 1) | u32::from(self.pending);
        self.pending = 0;
        self.history & (1 << 4) != 0
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct OscillatorVoice {
    block: block::Block,
    noise: noise::Noise,
    wavetable: wavetable::Wavetable,
    fm: FmVoice,
    harmonics: harmonics::Harmonics,
    waveshaping: waveshaping::Waveshaping,
    gate: low_pass_gate::LowPassGate,
    model: u64,
}

impl Unit for OscillatorVoice {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.model = ctx.ins.control(4).round().clamp(0., 4.) as u64;
        self.waveshaping = waveshaping::Waveshaping::new();
        self.block = block::Block::new();
        self.wavetable = wavetable::Wavetable::new();
        if self.model == 3 {
            self.noise = noise::Noise::new();
        }
        if self.model == 0 {
            self.fm.init(ctx)
        } else {
            ctx.outs.audio(0).fill(0.);
            ctx.outs.audio(1).fill(0.);
            DoneAction::Nothing
        }
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = ctx.ins.control(4).round().clamp(0., 4.) as u64;
        if model != self.model {
            self.fm = FmVoice::zeroed();
            self.harmonics = harmonics::Harmonics::zeroed();
            self.waveshaping = waveshaping::Waveshaping::new();
            self.block = block::Block::new();
            self.wavetable = wavetable::Wavetable::new();
            if model == 3 {
                self.noise = noise::Noise::new();
            }
            self.model = model;
        }
        let result = match model {
            0 => self.fm.process(ctx),
            1 => {
                self.harmonics.render(ctx);
                DoneAction::Nothing
            }
            2 => {
                self.waveshaping.render(ctx);
                DoneAction::Nothing
            }
            _ => {
                let p = block::Parameters::read(ctx);
                if model == 3 {
                    let settings = noise::Settings::new(&p);
                    self.block.render(ctx, p.patched, |sync, seed, lanes| {
                        self.noise.fill(&settings, sync, seed, lanes)
                    });
                } else {
                    self.block
                        .render(ctx, p.patched, |_, _, lanes| self.wavetable.fill(&p, lanes));
                }
                DoneAction::Nothing
            }
        };
        if ctx.ins.len() == 9 {
            self.gate.process(ctx);
        }
        if model == 4 {
            // The wavetable differentiator can produce a large startup transient.
            // Apply the original voice gain and output limits after the LPG.
            for lane in 0..2 {
                for sample in ctx.outs.audio(lane) {
                    *sample = (*sample * 0.6).clamp(-1., 1.);
                }
            }
        }
        result
    }
}

fn sine_pm(phase: u32, pm: f32) -> f32 {
    let increment = ((pm + 32.) * (TURN / 64.)) as u32;
    let phase = phase.wrapping_add(increment.wrapping_mul(64));
    let index = (phase >> 23) as f32 + (phase << 9) as f32 / TURN;
    crate::dsp::table(SINE, index)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct FmVoice {
    phase: [u32; 3],
    last: f32,
    fir: [f32; 2],
    previous: [f32; 4],
}

impl Unit for FmVoice {
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let hz = ctx.ins.control(0).clamp(1., 20_000.);
        let ratio = crate::dsp::table(RATIOS, ctx.ins.control(1).clamp(0., 1.) * 128.);
        let timbre = ctx.ins.control(2).clamp(0., 1.);
        let feedback = 2. * ctx.ins.control(3).clamp(0., 1.) - 1.;
        let modulator = hz * (ratio / 12.).exp2();
        let mod_note = 69. + 12. * (modulator / 440.).log2() - 24.;
        let taming = (1. - (mod_note - 72.) * 0.025).clamp(0., 1.);
        let rate = ctx.audio.sample_rate as f32 * 4.;
        let target = [
            hz / rate,
            (modulator / rate).min(0.5),
            2. * timbre * timbre * taming * taming,
            feedback,
        ];
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        let step: [f32; 4] =
            std::array::from_fn(|i| (target[i] - self.previous[i]) / out.len().max(1) as f32);
        for (main, sub) in out.iter_mut().zip(aux) {
            for (state, delta) in self.previous.iter_mut().zip(step) {
                *state += delta;
            }
            let [carrier, modulator, amount, feedback] = self.previous;
            let increment = (TURN * carrier) as u32;
            let phase_feedback = 0.5 * feedback.min(0.).powi(2);
            let mod_feedback = 0.25 * feedback.max(0.).powi(2);
            let mut head = self.fir;
            self.fir = [0.; 2];
            for j in 0..4 {
                self.phase[0] = self.phase[0].wrapping_add(increment);
                self.phase[1] = self.phase[1]
                    .wrapping_add((TURN * modulator * (1. + self.last * phase_feedback)) as u32);
                self.phase[2] = self.phase[2].wrapping_add(increment >> 1);
                let m = sine_pm(self.phase[1], mod_feedback * self.last);
                let c = sine_pm(self.phase[0], amount * m);
                let s = sine_pm(self.phase[2], amount * c * 0.25);
                self.last += 0.05 * (c - self.last);
                for (k, sample) in [c, s].into_iter().enumerate() {
                    head[k] += FIR[3 - j] * sample;
                    self.fir[k] += FIR[j] * sample;
                }
            }
            *main = head[0];
            *sub = head[1];
        }
        self.previous = target;
        DoneAction::Nothing
    }
}
