//! Selectable macro oscillator engines with independent main and auxiliary outputs.

mod analog_vcf;
mod block;
mod chiptune;
mod chord;
mod drums;
mod formant;
mod harmonics;
mod low_pass_gate;
mod noise;
mod oscillator;
mod particle;
mod phase_distortion;
mod physical;
mod six_op;
mod speech;
mod string_machine;
mod swarm;
mod terrain;
mod virtual_analog;
mod waveshaping;
mod wavetable;

use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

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
        // The low bits delay edges; the upper bits delay the corresponding gate level.
        self.history = ((self.history & 0x001f001f) << 1)
            | u32::from(self.pending)
            | (u32::from(self.high | self.pending) << 16);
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
    formant: formant::Formant,
    va: virtual_analog::VirtualAnalogEngine,
    strings: physical::Strings,
    modal: physical::Modal,
    particles: particle::Particles,
    speech: speech::Speech,
    six_op: six_op::SixOp,
    terrain: terrain::Terrain,
    machine: string_machine::StringMachine,
    chip: chiptune::Chip,
    vcf: analog_vcf::AnalogVcf,
    phase_distortion: phase_distortion::PhaseDistortion,
    chord: chord::Chord,
    swarm: swarm::SwarmEngine,
    bass_drum: drums::BassDrumEngine,
    hi_hat: drums::HiHat,
    snare_drum: drums::SnareDrumEngine,
    fm: FmVoice,
    harmonics: harmonics::Harmonics,
    waveshaping: waveshaping::Waveshaping,
    gate: low_pass_gate::LowPassGate,
    model: u32,
}

impl OscillatorVoice {
    fn select(&mut self, model: u32, ctx: &mut ProcessCtx<'_>) {
        self.model = model;
        match model {
            0 => self.fm = FmVoice::zeroed(),
            1 => self.harmonics = harmonics::Harmonics::zeroed(),
            2 => self.waveshaping = waveshaping::Waveshaping::new(),
            3 => self.noise = noise::Noise::new(),
            4 => self.wavetable = wavetable::Wavetable::new(),
            5 => self.formant = formant::Formant::zeroed(),
            6 => self.va.init(),
            7 => self.bass_drum.init(),
            8 => self.snare_drum.init(),
            9 => self.hi_hat = drums::HiHat::new(),
            10 => self.chord.init(),
            11 => self.swarm.init(),
            12 => self.modal.init(),
            13 => self.strings.init(ctx.aux.f32_mut()),
            14 => self.particles.init(ctx.aux.f32_mut()),
            15 => self.speech.init(),
            16 => self.vcf.init(),
            17 => self.phase_distortion.init(),
            18..=20 => self.six_op.init(),
            21 => self.terrain.init(),
            22 => self.machine.init(ctx.aux.f32_mut()),
            _ => self.chip.init(),
        }
        if model >= 3 {
            self.block = block::Block::new();
        }
    }
}

impl Unit for OscillatorVoice {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.select(ctx.ins.control(4).round().clamp(0., 23.) as u32, ctx);
        if self.model == 0 {
            self.fm.init(ctx)
        } else {
            ctx.outs.audio(0).fill(0.);
            ctx.outs.audio(1).fill(0.);
            DoneAction::Nothing
        }
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let model = ctx.ins.control(4).round().clamp(0., 23.) as u32;
        if model != self.model {
            self.select(model, ctx);
        }
        let gains = match model {
            3 => [-1., -1.],
            4 => [0.6, 0.6],
            5 => [0.7, 0.6],
            11 => [-3., 1.],
            12..=13 => [-1., 0.8],
            14 => [-2., 1.],
            15 => [-0.7, 0.8],
            16 | 18..=20 => [1., 1.],
            17 | 21 => [0.7, 0.7],
            23 => [0.5, 0.5],
            _ => [0.8, 0.8],
        };
        let mut speech_plays_word = false;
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
                let bank = if model == 15 {
                    self.speech.bank(p.harmonics)
                } else {
                    -1
                };
                speech_plays_word = bank >= 0 && p.patched;
                let expression = if model == 15 && p.patched && ctx.ins.len() >= 11 {
                    [9, 10].map(|i| finite_control(ctx, i, 0.).clamp(-1., 1.))
                } else {
                    [0.; 2]
                };
                if model == 3 {
                    let settings = noise::Settings::new(&p);
                    self.block
                        .render(ctx, p.patched, gains, |sync, _, seed, _, lanes, _| {
                            self.noise.fill(&settings, sync, seed, lanes)
                        });
                } else {
                    self.block.render(
                        ctx,
                        p.patched,
                        gains,
                        |strike, high, seed, accent, lanes, memory| match model {
                            4 => self.wavetable.fill(&p, lanes),
                            5 => self.formant.fill(&p, lanes),
                            6 => self.va.fill(&p, lanes),
                            7 => self.bass_drum.fill(&p, strike, accent, seed, lanes),
                            8 => self.snare_drum.fill(&p, strike, accent, seed, lanes),
                            9 => self.hi_hat.fill(&p, strike, accent, seed, lanes),
                            10 => self.chord.fill(&p, lanes),
                            11 => self.swarm.fill(&p, strike, seed, lanes),
                            12 => self.modal.fill(&p, strike, accent, seed, lanes),
                            13 => self.strings.fill(&p, strike, accent, seed, lanes, memory),
                            14 => self.particles.fill(&p, strike, seed, lanes, memory),
                            18..=20 => self.six_op.fill(
                                &p,
                                (model - 18) as usize,
                                strike,
                                high,
                                accent,
                                seed,
                                lanes,
                            ),
                            21 => self.terrain.fill(&p, None, lanes),
                            22 => self.machine.fill(&p, lanes, memory),
                            23 => self.chip.fill(&p, strike, seed, 0., lanes),
                            16 => self.vcf.fill(&p, lanes),
                            17 => self.phase_distortion.fill(&p, lanes),
                            _ => self
                                .speech
                                .fill(&p, bank, strike, seed, accent, expression, lanes),
                        },
                    );
                }
                DoneAction::Nothing
            }
        };
        if ctx.ins.len() >= 9
            && !(model == 23 && ctx.ins.control(6).round() == 1.)
            && !(18..=20).contains(&model)
            && !speech_plays_word
            && !(7..=9).contains(&model)
            && !(12..=13).contains(&model)
        {
            self.gate.process(ctx);
        }
        if model >= 4 {
            // The wavetable differentiator can produce a large startup transient.
            // Apply the original voice gain and output limits after the LPG.
            for (lane, gain) in gains.into_iter().enumerate() {
                for sample in ctx.outs.audio(lane) {
                    *sample = (*sample * if gain < 0. { 1. } else { gain }).clamp(-1., 1.);
                }
            }
        }
        result
    }
}

fn soft_clip(input: f32) -> f32 {
    let x = input.clamp(-3., 3.);
    x * (27. + x * x) / (27. + 9. * x * x)
}

fn sine(phase: f32) -> f32 {
    crate::dsp::table(SINE, phase.fract() * 512.)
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
        let ratio = crate::dsp::table(
            crate::dsp::FM_RATIOS,
            ctx.ins.control(1).clamp(0., 1.) * 128.,
        );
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

pub(crate) struct Constructor;

impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.num_outputs != 2 || !matches!(ctx.input_rates.len(), 5 | 9 | 11) {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            OscillatorVoice::zeroed(),
            (physical::MEMORY * size_of::<f32>()).max(particle::MEMORY),
            align_of::<f32>(),
        ))
    }
}
