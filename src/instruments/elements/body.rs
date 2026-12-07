//! Elements' native 32 kHz voices, exciters, stereo pickups and reverb.

use super::sources::{AirMemory, Knobs, Sources};
use crate::dsp::{
    filter::Filter,
    held_sample_width,
    modal_resonator::{partials, weights},
    reverb,
};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::{
    unit::{
        registry::{BuildContext, UnitDef},
        unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit,
    },
    BuildError,
};

pub(super) const RATE: f32 = 32000.;
const MODES: usize = 52;
const BOWED: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Memory {
    air: AirMemory,
    strings: super::strings::Strings,
    ominous: super::ominous::Ominous,
    delays: [[f32; 1024]; BOWED],
    room: [i16; reverb::MEMORY],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Body {
    time: f64,
    input_area: f64,
    blow_area: f64,
    sources: Sources,
    gate: u32,
    edges: u32,
    voice_gates: [u32; 2],
    filters: [Filter; MODES],
    bowed: [Filter; BOWED],
    loss: [f32; BOWED],
    period: [u32; BOWED],
    room: reverb::Reverb,
    held: [f32; 2],
    position: f32,
    position_step: f32,
    phase: f32,
    bow_force: f32,
    count: u32,
    head: u32,
    tick: u32,
    odd: u32,
    enabled: u32,
}

#[derive(Clone, Copy)]
pub(super) struct Settings {
    pub(super) frequency: f32,
    pub(super) geometry: f32,
    pub(super) brightness: f32,
    pub(super) damping: f32,
    pub(super) position: f32,
    pub(super) space: f32,
}

impl Body {
    fn reset(&mut self, memory: &mut Memory) {
        *self = Self::zeroed();
        memory.delays.iter_mut().for_each(|d| d.fill(0.));
        memory.room.fill(0);
        memory.strings.reset();
        memory.ominous.reset();
        memory.air = AirMemory::zeroed();
        self.sources.reset();
        self.room.reset(RATE);
        self.enabled = 1;
        for f in &mut self.filters {
            f.configure(
                std::f32::consts::PI * 0.01 * (1. + 0.3736 * (std::f32::consts::PI * 0.01).powi(2)),
                100.,
            );
        }
    }

    fn configure(&mut self, s: Settings, mute: f32) {
        self.odd ^= 1;
        self.count = 0;
        let tuning = partials(
            s.frequency / RATE,
            s.geometry,
            s.brightness,
            (s.damping - mute).max(0.) * 0.8,
        );
        for (i, (filter, (frequency, g, q))) in self.filters.iter_mut().zip(tuning).enumerate() {
            if frequency < 0.49 {
                self.count = i as u32 + 1;
            }
            if i <= 24 || i & 1 == self.odd as usize {
                filter.configure(g, q);
                if i < BOWED {
                    let f = frequency.min(0.49);
                    let mut period = (1. / f) as u32;
                    while period >= 1024 {
                        period >>= 1;
                    }
                    self.period[i] = period;
                    let q = 1. + f * 1500.;
                    self.loss[i] = 1. / q;
                    self.bowed[i].configure(g, q);
                }
            }
        }
        self.position_step = (s.position - self.position) / 16.;
    }

    fn sample(
        &mut self,
        memory: &mut Memory,
        s: Settings,
        [raw, bow, mute, bleed]: [f32; 4],
    ) -> [f32; 2] {
        if self.enabled >= 2 {
            let [raw, center, side] = memory.strings.sample(
                s,
                self.enabled == 3,
                raw,
                mute,
                self.tick,
                &mut self.sources,
            );
            self.tick = (self.tick + 1) & 15;
            return self.mix(memory, s, raw, center + bleed, side);
        }
        if self.tick == 0 {
            self.configure(s, mute);
        }
        self.tick = (self.tick + 1) & 15;
        self.position += self.position_step;
        self.phase += 0.5 / RATE;
        if self.phase >= 1. {
            self.phase -= 1.;
        }
        let side_position = 0.1 + self.phase.min(1. - self.phase);
        let input = raw * 0.125;
        let mut center = 0.;
        let mut side = 0.;
        for ((filter, a), b) in self.filters[..self.count as usize]
            .iter_mut()
            .zip(weights(self.position))
            .zip(weights(side_position))
        {
            let sample = filter.tick(input).0;
            center += sample * a;
            side += sample * b;
        }
        side -= center;
        let mut feedback = 0.;
        for (i, (line, a)) in memory
            .delays
            .iter_mut()
            .zip(weights(self.position))
            .take(self.count as usize)
            .enumerate()
        {
            let delayed = 0.99 * line[((self.head + self.period[i]) & 1023) as usize];
            feedback += delayed;
            let y = self.bowed[i].tick((input + self.bow_force) + delayed).0 * self.loss[i];
            line[self.head as usize] = y;
            center += y * a * 8.;
        }
        self.head = self.head.wrapping_sub(1) & 1023;
        let difference = 0.13 * bow - feedback;
        let x = (difference * 6.).abs() + 0.75;
        self.bow_force = difference * (0.25 / x.powi(4)).clamp(0.0025, 0.245);
        self.mix(memory, s, raw, center + bleed, side)
    }

    fn mix(
        &mut self,
        memory: &mut Memory,
        s: Settings,
        raw: f32,
        center: f32,
        side: f32,
    ) -> [f32; 2] {
        let space = s.space.min(1.);
        let raw_gain = (2. - space * 20.).clamp(0., 1.);
        let spread = (space - 0.1).max(0.);
        let side = side * spread.min(0.7);
        let l = center + side;
        let clip = |x: f32| x * (27. + x * x) / (27. + 9. * x * x);
        let dry = [center - side, l + (raw - l) * raw_gain];
        let dry = if self.enabled == 4 {
            dry
        } else {
            dry.map(clip)
        };
        let mix = (spread - 0.5).max(0.);
        let freeze = s.space >= 1.75;
        let wet = self.room.tick(
            reverb::Model::Elements,
            &mut memory.room,
            if freeze { 0. } else { (dry[0] + dry[1]) * 0.2 },
            if freeze { 1. } else { 0.35 + 1.2 * mix },
            if freeze { 1. } else { 0.7 },
        );
        std::array::from_fn(|i| dry[i] + (wet[i] - dry[i]) * mix)
    }
}

impl Unit for Body {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.control(10) < 0.5 {
            self.enabled = 0;
            return self.init(ctx);
        }
        let knob = |k, fallback: f32, min, max| {
            let x = ctx.ins.control(k);
            if x.is_finite() {
                x.clamp(min, max)
            } else {
                fallback
            }
        };
        let settings = Settings {
            frequency: knob(4, 110., 16., 6000.),
            geometry: knob(5, 0.25, 0., 1.),
            brightness: knob(6, 0.5, 0., 1.),
            damping: knob(7, 0.5, 0., 1.),
            position: knob(8, 0.25, 0., 1.),
            space: knob(9, 0.15, 0., 2.),
        };
        let knobs = (ctx.ins.len() == 22).then(|| Knobs {
            bow: knob(11, 0., 0., 1.),
            blow: knob(12, 0., 0., 1.),
            strike: knob(13, 0., 0., 1.),
            model: knob(14, 0., 0., 4.).round() as u32,
            shape: knob(15, 0.5, 0., 1.),
            timbre: knob(16, 0.5, 0., 1.),
            signature: knob(17, 0., 0., 1.),
            envelope: knob(18, 1., 0., 1.),
            friction: knob(19, 0.5, 0., 1.),
            flow: knob(20, 0.5, 0., 1.),
            air: knob(21, 0.5, 0., 1.),
            strength: knob(3, 0.5, 0., 1.),
        });
        let dc_model = knob(10, 1., 1., 4.).round() as u32;
        let audio = [0, 1, 2, 3].map(|port| ctx.ins.audio(port));
        let dc = [0, 1, 2, 3].map(|port| ctx.ins.control(port));
        let rate = ctx.audio.sample_rate;
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        let Some(memory) = ctx.aux.cast_mut::<Memory>().first_mut() else {
            out.fill(0.);
            aux.fill(0.);
            return DoneAction::Nothing;
        };
        let model = if knobs.is_some() { dc_model } else { 1 };
        if self.enabled == 0 {
            self.reset(memory);
        }
        for (i, (l, r)) in out.iter_mut().zip(aux).enumerate() {
            let source: [f32; 4] = std::array::from_fn(|k| {
                let x = audio[k].get(i).copied().unwrap_or(dc[k]);
                if x.is_finite() {
                    x
                } else {
                    0.
                }
            });
            if knobs.is_some() {
                let high = u32::from(source[1] > 0.);
                if high != self.gate {
                    self.edges |= if high == 1 { 1 } else { 2 };
                    self.gate = high;
                }
            }
            let mut left = f64::from(RATE);
            let mut sum = [0_f64; 2];
            while left > 0. {
                let (tick, width) = held_sample_width(&mut self.time, rate, &mut left);
                self.input_area += f64::from(source[0]) * width / rate;
                self.blow_area += f64::from(source[2]) * width / rate;
                if tick {
                    let external = [self.input_area as f32, self.blow_area as f32];
                    self.held = if let Some(k) = knobs {
                        let rise = self.edges & 1 != 0;
                        let fall = !rise && self.edges & 2 != 0;
                        if rise || fall {
                            self.edges &= if rise { !1 } else { !2 };
                            self.tick = 0;
                        }
                        let high = rise || self.gate != 0;
                        if self.tick == 0 {
                            self.enabled = model;
                        }
                        let previous = &mut self.voice_gates[usize::from(self.enabled == 4)];
                        let gates = [
                            high,
                            rise || (high && *previous == 0),
                            fall || (!high && *previous != 0),
                        ];
                        *previous = u32::from(high);
                        if self.enabled == 4 {
                            let [raw, center, side] = memory
                                .ominous
                                .sample(settings, k, gates, external, self.tick);
                            self.tick = (self.tick + 1) & 15;
                            self.mix(memory, settings, raw, center, side)
                        } else {
                            let excitation = self.sources.sample(
                                &mut memory.air,
                                k,
                                [settings.frequency, settings.damping, settings.brightness],
                                gates,
                                external,
                            );
                            self.sample(memory, settings, excitation)
                        }
                    } else {
                        self.sample(
                            memory,
                            settings,
                            [external[0], source[1], source[2], source[3]],
                        )
                    };
                    self.blow_area = 0.;
                    self.input_area = 0.;
                }
                for (s, v) in sum.iter_mut().zip(self.held) {
                    *s += width * f64::from(v);
                }
            }
            [*l, *r] = sum.map(|v| (v / f64::from(RATE)) as f32);
        }
        DoneAction::Nothing
    }
}

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if !matches!(ctx.input_rates.len(), 11 | 22) || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Body::zeroed(),
            size_of::<Memory>(),
            align_of::<Memory>(),
        ))
    }
}
