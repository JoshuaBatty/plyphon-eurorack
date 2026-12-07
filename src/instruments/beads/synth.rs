//! Continuous wavetable voice, dry/grain balance, stereo reverb and output limiting.
use super::{
    allocator::{Allocator, Settings},
    reverb::Reverb,
    wavetable::read_wave,
    WaveSettings,
};
use crate::dsp::{bipolar_noise, held_sample_width, lookup_pitch_ratio};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if !matches!(ctx.input_rates.len(), 11 | 19) || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Synth::zeroed(),
            32768 * size_of::<i16>(),
            align_of::<i16>(),
        ))
    }
}

const RATE: f32 = 48000.;
const FADE: u32 = 1200;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Synth {
    remaining: f64,
    allocator: Allocator,
    reverb: Reverb,
    phase: f32,
    wave: f32,
    previous: f32,
    lp: [f32; 2],
    walk_phase: f32,
    walk_from: f32,
    walk_to: f32,
    seed: u32,
    fade: u32,
    bank: u32,
    next_bank: u32,
    quantum: u32,
    value: [f32; 6],
    step: [f32; 6],
    peaks: [[f32; 2]; 2],
    held: [f32; 2],
}

pub(super) fn limit(frame: [f32; 2], peak: &mut [f32; 2], decay: f32, ceiling: f32) -> [f32; 2] {
    let level = frame[0].abs().max(frame[1].abs()).min(40.);
    let follow = |y: &mut f32, x: f32, atk| *y += (x - *y) * if x > *y { atk } else { decay };
    follow(&mut peak[0], level, 0.1);
    let first = peak[0];
    follow(&mut peak[1], first, 0.5);
    frame.map(|x| x * (ceiling / peak[1]).min(1.))
}

impl Unit for Synth {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.value[0] = 130.81 / RATE;
        self.walk_to = 1.;
        self.seed = 0x21;
        self.peaks = [[0.5; 2]; 2];
        self.reverb.init(RATE);
        self.allocator.init();
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let Some((left, right)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        if ctx.ins.control(2) < 0.5 {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        }
        let knob = |i, min, max| {
            let v = ctx.ins.control(i);
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                0.
            }
        };
        let bank = knob(3, 0., 11.).round() as u32;
        let quant = [16., 65536., 128., 65536.][knob(4, 0., 3.).round() as usize];
        let note = lookup_pitch_ratio(knob(5, -36., 36.)) * (130.81 / RATE);
        let pos = knob(6, 0., 1.);
        let drift = knob(7, -1., 1.);
        let freeze = knob(8, 0., 1.) >= 0.5;
        let mix = knob(9, 0., 1.);
        let amount = knob(10, 0., 1.);
        let reverb_mix = amount * amount * 0.8;
        let time = 0.3 + 0.6 * (amount * amount * amount);
        let send = reverb_mix * (2. - reverb_mix);
        let input_gain = 0.2 * (1. - 0.333 * time);
        let target = [
            note.min(0.25),
            (1. - mix) * (1. + mix) * 0.5,
            mix * (2. - mix),
            (1. - reverb_mix) * (1. + reverb_mix),
            0.4 / input_gain,
            send * (2. - send) * input_gain,
        ];
        let allocation = (ctx.ins.len() == 19 && knob(12, 0., 4.) >= 0.5).then(|| Settings {
            wave: WaveSettings::at_frequency(
                bank as f32,
                knob(4, 0., 3.),
                lookup_pitch_ratio(knob(5, -36., 36.)) * 130.81 * (1. / RATE),
            ),
            position: pos,
            duration: knob(14, 0.005, 4.) * RATE,
            shape: knob(15, 0., 1.),
            scatter: knob(16, 0., 1.),
            mode: knob(12, 0., 4.).round() as u32,
            density: knob(13, 0., 80.),
            sync: knob(17, 0., 1.),
            mono: knob(18, 0., 1.) >= 0.5,
        });
        let mem = ctx.aux.cast_mut::<i16>();
        if mem.len() < 32768 {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        }
        for (i, (l, r)) in left.iter_mut().zip(right).enumerate() {
            if allocation.is_some() {
                self.allocator.gate(
                    ctx.ins
                        .audio(11)
                        .get(i)
                        .copied()
                        .unwrap_or_else(|| ctx.ins.control(11))
                        > 0.,
                );
            }
            let mut remain = f64::from(RATE);
            let mut pair = [0.; 2];
            while remain > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut remain);
                if tick {
                    if self.quantum == 0 {
                        if self.bank != bank && self.fade == 0 {
                            self.next_bank = bank;
                            self.fade = FADE;
                        }
                        self.step = std::array::from_fn(|j| (target[j] - self.value[j]) / 12.);
                    }
                    self.quantum = (self.quantum + 1) % 12;
                    for (v, delta) in self.value.iter_mut().zip(self.step) {
                        *v += delta;
                    }
                    if !freeze {
                        self.walk_phase += (if drift <= 0. { 0.25 } else { 4. }) * (1.01 / RATE);
                        if self.walk_phase >= 1. {
                            self.walk_phase -= 1.;
                            self.walk_from = self.walk_to;
                            self.walk_to = bipolar_noise(&mut self.seed);
                            if allocation.is_some() {
                                self.allocator.advance_drift();
                            }
                        }
                    }
                    let p = self.walk_phase;
                    let walk =
                        self.walk_from + (self.walk_to - self.walk_from) * (p * p * (3. - 2. * p));
                    self.wave += 0.025 * ((pos + drift * walk).clamp(0., 1.) - self.wave);
                    let scan = self.wave * 15.;
                    let freq = self.value[0];
                    self.phase += freq;
                    if self.phase >= 1. {
                        self.phase -= 1.;
                    }
                    if self.fade > 0 {
                        self.fade -= 1;
                        if self.fade == FADE / 2 {
                            self.bank = self.next_bank;
                        }
                    }
                    let next = read_wave(self.bank * 16 + scan as u32, scan.fract(), self.phase);
                    let cutoff = (256. * freq).min(1.);
                    self.lp[0] +=
                        cutoff * ((next - self.previous) * (1. / (freq * 131072.)) - self.lp[0]);
                    self.lp[1] += cutoff * (self.lp[0] - self.lp[1]);
                    self.previous = next;
                    let osc = ((self.lp[1] * quant).trunc()
                        * self.fade.abs_diff(FADE / 2) as f32
                        * (2. / quant / FADE as f32))
                        .clamp(-1., 1.);
                    let wet = if let Some(settings) = &allocation {
                        self.allocator.tick(settings, freeze)
                    } else {
                        std::array::from_fn(|ch| {
                            ctx.ins
                                .audio(ch)
                                .get(i)
                                .copied()
                                .unwrap_or_else(|| ctx.ins.control(ch))
                        })
                    };
                    let frame = wet.map(|x| {
                        self.value[1] * osc + self.value[2] * if x.is_finite() { x } else { 0. }
                    });
                    let frame = limit(frame, &mut self.peaks[0], 1. / (RATE * 4.), 0.9);
                    let frame = self.reverb.tick(mem, frame, &self.value, time, 0.6);
                    self.held = limit(frame, &mut self.peaks[1], 1. / (RATE * 6.), 0.9);
                }
                for (sum, sample) in pair.iter_mut().zip(self.held) {
                    *sum += f64::from(sample) * width;
                }
            }
            [*l, *r] = pair.map(|v| (v / f64::from(RATE)) as f32);
        }
        DoneAction::Nothing
    }
}
