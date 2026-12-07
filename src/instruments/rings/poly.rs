//! A Rings part shares eight strings across the active notes. Strums assign notes
//! to voices; the odd and even voices feed separate outputs.

use super::organ::Organ;
use super::{
    dc_block, dirty_cutoff, fm::Fm, hermite, noise, reverb, sympathetic, StringLoop,
    StringSettings, StringVoice, LINE_LENGTH,
};
use crate::dsp::{
    held_sample_width, limit_pickups, lookup_pitch_ratio, modal_resonator::Resonator,
};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const RATE: f32 = 48000.;
const BLOCK: usize = 24;
const LFO: [f32; 8] = [0.5, 0.4, 0.35, 0.23, 0.211, 0.2, 0.171, 0.];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Notes {
    median: [f32; 4],
    delayed: [f32; 8],
    head: u32,
    current: f32,
    stable: f32,
    coefficient: f32,
    stable_coefficient: f32,
}

impl Notes {
    fn process(&mut self, note: f32, strum: bool, slow: f32) {
        if strum || (note - self.current).abs() > 0.4 {
            self.current = note;
            self.stable = note;
            self.median.fill(note);
            self.coefficient = 0.5;
            self.stable_coefficient = slow;
        } else {
            self.median.rotate_left(1);
            self.median[3] = note;
            let mut sorted = self.median;
            sorted.sort_unstable_by(f32::total_cmp);
            self.current += self.coefficient * (0.5 * (sorted[1] + sorted[2]) - self.current);
            self.stable += self.stable_coefficient * (self.current - self.stable);
            self.coefficient += 0.01 * (slow - self.coefficient);
            self.stable_coefficient += 0.01 * (0.01 - self.stable_coefficient);
            self.delayed[self.head as usize] = self.stable;
            self.head = (self.head + 1) & 7;
        }
    }

    fn before_edge(&self) -> f32 {
        self.delayed[self.head as usize]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Voice {
    modal: Resonator,
    string: StringVoice,
    fm: Fm,
    pitch: f32,
    position: f32,
    step: f32,
    modes: u32,
    pluck_seed: u32,
    impulse: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Part {
    time: f64,
    area: f64,
    organ: Organ,
    voices: [Voice; 4],
    strings: [StringLoop; 8],
    lines: [[f32; LINE_LENGTH]; 8],
    room: reverb::Reverb,
    memory: [i16; reverb::MEMORY],
    lfo: [[f32; 3]; 8],
    tuned: [f32; 8],
    notes: Notes,
    held: [f32; 2],
    peak: f32,
    active: u32,
    step: u32,
    random: u32,
    tick: u32,
    gate: u32,
    trigger: u32,
    padding: u32,
}

pub(super) const BYTES: usize = size_of::<Part>().next_multiple_of(size_of::<[f32; LINE_LENGTH]>());

#[derive(Clone, Copy)]
struct Patch {
    model: u32,
    effect: u32,
    voices: usize,
    tonic: f32,
    structure: f32,
    bright: f32,
    damping: f32,
    position: f32,
    internal: bool,
    chord: u32,
}

impl Part {
    fn memory(bytes: &mut [u8]) -> Option<&mut Self> {
        bytemuck::try_from_bytes_mut(bytes.get_mut(..size_of::<Self>())?).ok()
    }

    pub(super) fn reset(ctx: &mut ProcessCtx<'_>) {
        let bytes = ctx.aux.cast_mut::<u8>();
        bytes.fill(0);
        let Some(part) = Self::memory(bytes) else {
            return;
        };
        part.random = 0x21;
        part.peak = 0.5;
        part.room.reset(RATE);
        part.organ.init();
        part.notes.current = 69.;
        part.notes.stable = 69.;
        part.notes.median.fill(69.);
        part.notes.coefficient = 0.5;
        part.notes.stable_coefficient = 0.05;
        for (i, v) in part.voices.iter_mut().enumerate() {
            v.fm.reset(RATE);
            v.string.reset(RATE);
            v.pitch = i as f32 * 0.05;
        }
        for (i, s) in part.strings.iter_mut().enumerate() {
            s.start(RATE);
            let f = 0.25 - (24. / RATE) * LFO[i];
            let coefficient = 16. * f * (1. - 2. * f);
            part.lfo[i] = [0.5, coefficient * 0.25, coefficient];
            part.tuned[i] = 220. / RATE;
        }
    }

    fn configure(&mut self, p: Patch, played: f32, strum: bool) {
        self.notes.process(played, strum, 0.05);
        if strum {
            self.voices[self.active as usize].pitch = self.notes.before_edge();
            self.active = if p.voices == 3 {
                let sequence = [1, 0, 2, 1, 0, 2, 1, 0];
                let next = sequence[self.step as usize];
                self.step = (self.step + 1) & 7;
                next
            } else {
                (self.active + 1) % p.voices as u32
            };
        }
        self.voices[self.active as usize].pitch = self.notes.current;
        let strings = if matches!(p.model, 2 | 3) {
            8 / p.voices
        } else {
            1
        };
        let bright = p.bright * (2. - p.bright);
        let dispersion = if p.structure < 0.24 {
            (p.structure - 0.24) * 4.166
        } else {
            (p.structure - 0.26).max(0.) * 1.35135
        };
        for (i, v) in self.voices.iter_mut().take(p.voices).enumerate() {
            let active = i == self.active as usize;
            let pitch = p.tonic + v.pitch;
            let f = (440. / RATE) * lookup_pitch_ratio(pitch - 69.);
            let cutoff = if !active {
                10. / RATE
            } else if p.internal {
                f * lookup_pitch_ratio((bright - 0.5) * 96.)
            } else {
                0.4 * lookup_pitch_ratio((bright - 1.) * 108.)
            };
            let cutoff = cutoff.min(0.499);
            v.string
                .exciter
                .configure(dirty_cutoff(cutoff), if p.internal { 1.5 } else { 0.8 });
            let trigger = strum && active && p.internal;
            if p.model == 4 {
                v.fm.configure(
                    RATE,
                    BLOCK as u32,
                    [f * RATE, p.structure, p.bright, p.damping, p.position],
                );
                continue;
            }
            if p.model == 0 {
                v.modes = v.modal.configure(
                    f,
                    p.structure,
                    p.bright,
                    p.damping,
                    (64 / p.voices - 4) & !1,
                ) as u32;
                v.step = (p.position - v.position) / BLOCK as f32;
                v.impulse = if trigger {
                    0.25 * lookup_pitch_ratio(cutoff * cutoff * 24.) / cutoff
                } else {
                    0.
                };
                continue;
            }
            let offsets = sympathetic::tuning(
                p.voices,
                (p.model == 3).then_some(p.chord),
                p.structure,
                -v.pitch,
            );
            if trigger {
                v.string.plucker.trigger(f, cutoff, p.position);
            }
            v.pluck_seed = self.random;
            if p.internal {
                for _ in 0..v.string.plucker.remaining.min(BLOCK as u32) {
                    noise(&mut self.random);
                }
            }
            for (j, offset) in offsets.into_iter().take(strings).enumerate() {
                let k = i + j * p.voices;
                let [y, previous, coefficient] = self.lfo[k];
                self.lfo[k] = [coefficient * y - previous, y, coefficient];
                let mut bright = p.bright;
                let mut damping = if p.model == 5 {
                    p.damping * (2. - p.damping)
                } else {
                    p.damping
                };
                let mut position = p.position;
                let mut glide = 1.;
                if j > 0 && p.internal {
                    bright *= 2. - bright;
                    bright *= 2. - bright;
                    damping = 0.7 + 0.27 * p.damping;
                    position += (y + 0.5) * (0.5 - (0.5 - position).abs()) * 0.9;
                    glide = lookup_pitch_ratio((bright - 1.) * 36.);
                }
                damping += j as f32 / strings as f32 * (0.95 - damping);
                let target = if strings > 1 {
                    (440. / RATE) * lookup_pitch_ratio((pitch + offset) - 69.)
                } else {
                    f
                };
                self.tuned[k] += glide * (target - self.tuned[k]);
                let settings = StringSettings {
                    frequency: self.tuned[k],
                    brightness: bright,
                    damping,
                    position,
                    dispersion,
                };
                if matches!(p.model, 1 | 5) {
                    v.string.dispersion.bridge_pole = 1. - 20. / RATE;
                    v.string.dispersion.noise_filter = lookup_pitch_ratio((bright - 1.) * 48.);
                    v.string
                        .loop_state
                        .configure(RATE, settings, BLOCK, |o| lookup_pitch_ratio(o * 12.));
                    v.string.seed = self.random;
                    for _ in 0..v.string.loop_state.source_ticks(BLOCK) {
                        noise(&mut self.random);
                    }
                } else {
                    self.strings[k]
                        .configure(RATE, settings, BLOCK, |o| lookup_pitch_ratio(o * 12.));
                }
            }
        }
    }

    fn sample(&mut self, p: Patch, played: f32, input: f32) -> [f32; 2] {
        let edge = self.trigger != 0;
        if p.model == 6 {
            if self.tick == 0 {
                self.notes.process(played, edge, 0.1);
                self.organ.block(
                    p.voices,
                    p.chord,
                    p.tonic,
                    self.notes.current,
                    self.notes.before_edge(),
                    edge,
                    p.bright,
                    p.damping,
                );
                self.organ
                    .effect(p.effect, p.position, &mut self.memory, &mut self.room);
                self.trigger = 0;
            }
            let mix =
                self.organ
                    .sample(self.tick as usize, input, &mut self.room, &mut self.memory);
            self.tick = (self.tick + 1) % BLOCK as u32;
            return limit_pickups(mix, &mut self.peak, 1.);
        }
        if self.tick == 0 || edge {
            self.configure(p, played, edge);
            self.tick = 0;
        }
        self.trigger = 0;
        self.tick = (self.tick + 1) % BLOCK as u32;
        let mut mix = [0.; 2];
        let strings = if matches!(p.model, 2 | 3) {
            8 / p.voices
        } else {
            1
        };
        for (i, v) in self.voices.iter_mut().take(p.voices).enumerate() {
            let active = i == self.active as usize;
            let x = if active { input } else { 0. };
            let pair = match p.model {
                0 => {
                    let x = v.string.exciter.tick(x + v.impulse).1;
                    v.impulse = 0.;
                    v.position += v.step;
                    v.modal.pickups(x, v.position, v.modes as usize)
                }
                4 => v.fm.tick(x, active && p.internal && edge, 1.),
                _ => {
                    let mut x = v.string.exciter.tick(x / (2. * strings as f32).sqrt()).1;
                    if p.internal {
                        x += v.string.plucker.tick(&mut v.pluck_seed);
                    }
                    x = dc_block(x, &mut v.string.input_dc, 1. - 10. / RATE);
                    if matches!(p.model, 1 | 5) {
                        v.string.pickups(x)
                    } else {
                        let mut pair = [0.; 2];
                        for j in 0..strings {
                            let k = i + j * p.voices;
                            let pick = self.strings[k].tick(
                                &mut self.lines[k],
                                x,
                                |line, head, delay, _| hermite(line, head, delay),
                            );
                            pair[0] += pick[0];
                            pair[1] += pick[1];
                            if j == 0 && p.internal {
                                x = (0.2 / strings as f32) * (pick[0] - pick[1]);
                            }
                        }
                        pair
                    }
                }
            };
            if p.voices == 1 {
                mix = pair;
            } else {
                mix[i & 1] += pair[0] - pair[1];
            }
        }
        if p.model == 5 {
            mix = super::string_reverb::string_mix(
                &mut self.room,
                &mut self.memory,
                mix,
                p.position,
                p.bright,
                p.damping,
            );
        }
        limit_pickups(
            mix,
            &mut self.peak,
            [1.4, 1.4, 1., 1., 0.7, 1.4][p.model as usize],
        )
    }

    pub(super) fn render(ctx: &mut ProcessCtx<'_>, voices: u32, model: u32, chord: u32) {
        let knob = |k, fallback: f32, lo, hi| {
            let value = ctx.ins.control(k);
            if value.is_finite() {
                value.clamp(lo, hi)
            } else {
                fallback
            }
        };
        let frequency = knob(2, 220., 8., 16000.);
        let note_connected = ctx.ins.control(11) > 0.;
        let midi = 69. + 12. * (frequency / 440.).log2();
        let patch = Patch {
            model,
            effect: if model == 6 {
                knob(12, 4., 0., 5.).round() as u32
            } else {
                0
            },
            voices: voices as usize,
            tonic: if note_connected { midi } else { 57. },
            structure: knob(3, 0.25, 0., 1.),
            bright: knob(4, 0.5, 0., 1.),
            damping: knob(5, 0.3, 0., 1.),
            position: knob(6, 0.25, 0., 1.),
            internal: ctx.ins.control(8) >= 0.5,
            chord,
        };
        let audio = ctx.ins.audio(0);
        let audio_dc = ctx.ins.control(0);
        let gates = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let notes = ctx.ins.audio(10);
        let note_dc = ctx.ins.control(10);
        let rate = ctx.audio.sample_rate;
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        let Some(part) = Self::memory(ctx.aux.cast_mut::<u8>()) else {
            out.fill(0.);
            aux.fill(0.);
            return;
        };
        for (i, (l, r)) in out.iter_mut().zip(aux).enumerate() {
            let high = u32::from(gates.get(i).copied().unwrap_or(gate_dc) > 0.);
            if high > part.gate {
                part.trigger = 1;
            }
            part.gate = high;
            let x = audio.get(i).copied().unwrap_or(audio_dc);
            let x = if x.is_finite() { f64::from(x) } else { 0. };
            let played = if note_connected {
                notes.get(i).copied().unwrap_or(note_dc)
            } else {
                midi - 57.
            };
            let played = if played.is_finite() {
                played.clamp(-120., 120.)
            } else {
                0.
            };
            let mut left = f64::from(RATE);
            let mut sum = [0_f64; 2];
            while left > 0. {
                let (tick, width) = held_sample_width(&mut part.time, rate, &mut left);
                part.area += x * width / rate;
                if tick {
                    part.held = part.sample(patch, played, part.area as f32);
                    part.area = 0.;
                }
                for (s, v) in sum.iter_mut().zip(part.held) {
                    *s += f64::from(v) * width;
                }
            }
            [*l, *r] = sum.map(|v| (v / f64::from(RATE)) as f32);
        }
    }
}
