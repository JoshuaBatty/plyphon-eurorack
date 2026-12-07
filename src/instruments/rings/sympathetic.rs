//! Eight tuned strings driven by an external exciter or a common plucked string.

use super::{
    dc_block, dirty_cutoff, hermite, Filter, Plucker, StringLoop, StringSettings, LINE_LENGTH,
};
use crate::dsp::semitones_to_ratio;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

pub(super) const STRINGS: usize = 8;
const LFO_HZ: [f32; STRINGS] = [0.5, 0.4, 0.35, 0.23, 0.211, 0.2, 0.171, 0.];

// Bryan Noll's eight-string voicings in semitones relative to the played note.
const CHORDS: [[f32; STRINGS]; 11] = [
    [-12., -0.01, 0., 0.01, 0.02, 11.98, 11.99, 12.], // octave
    [-12., -5., 0., 6.99, 7., 11.99, 12., 19.],       // fifth
    [-12., -5., 0., 5., 7., 11.99, 12., 17.],         // sus4
    [-12., -5., 0., 3., 7., 3.01, 12., 19.],          // minor
    [-12., -5., 0., 3., 7., 3.01, 10., 19.],          // m7
    [-12., -5., 0., 3., 14., 3.01, 10., 19.],         // m9
    [-12., -5., 0., 3., 7., 3.01, 10., 17.],          // m11
    [-12., -5., 0., 2., 7., 9., 16., 19.],            // 6/9
    [-12., -5., 0., 4., 7., 11., 14., 19.],           // M9
    [-12., -5., 0., 4., 7., 11., 10.99, 19.],         // M7
    [-12., -5., 0., 4., 7., 11.99, 12., 19.],         // major
];

pub(super) fn select_chord(structure: f32, previous: u32) -> u32 {
    if !structure.is_finite() {
        return previous;
    }
    let position = structure.clamp(0., 1.) * (CHORDS.len() - 1) as f32;
    let hysteresis = if position > previous as f32 {
        -0.1
    } else {
        0.1
    };
    (position + hysteresis + 0.5) as u32
}

// Four strings move between scale tones. Three more slightly detune earlier strings.
fn intervals(structure: f32, count: usize, tonic: f32) -> [f32; STRINGS] {
    let scale = [tonic, -12., -7.01955, 0., 7.01955, 12., 19.01955, 24., 24.];
    let mut spread = structure;
    let mut notes = [0.; STRINGS];
    let doubled = (count - 1) / 2;
    let distinct = count - doubled;
    for note in &mut notes[1..distinct] {
        let x = spread * 7.;
        let i = x as usize;
        let t = x.fract();
        let t = if t < 0.5 {
            0.5 * (2. * t).powi(16)
        } else {
            1. - 0.5 * (2. - 2. * t).powi(16)
        };
        *note = scale[i] + t * (scale[i + 1] - scale[i]);
        spread += (1. - spread) * 0.2;
    }
    for (i, offset) in [0.013, 0.011, 0.007].into_iter().take(doubled).enumerate() {
        notes[i + distinct] = notes[i] + offset;
    }
    notes
}

pub(super) fn tuning(
    voices: usize,
    chord: Option<u32>,
    structure: f32,
    tonic: f32,
) -> [f32; STRINGS] {
    let Some(chord) = chord.map(|c| c as usize) else {
        return intervals(structure, STRINGS / voices, tonic);
    };
    if voices == 1 {
        return CHORDS[chord];
    }
    const FOUR: [[f32; 4]; 11] = [
        [-12., 0., 0.01, 12.],
        [-12., 6.99, 7., 12.],
        [-12., 5., 7., 12.],
        [-12., 3., 11.99, 12.],
        [-12., 3., 10., 12.],
        [-12., 3., 10., 14.],
        [-12., 3., 10., 17.],
        [-12., 2., 9., 16.],
        [-12., 4., 11., 14.],
        [-12., 4., 7., 11.],
        [-12., 4., 7., 12.],
    ];
    let mut notes = [0.; STRINGS];
    if voices == 2 {
        notes[..4].copy_from_slice(&FOUR[chord]);
    } else if chord == 10 {
        notes[..2].copy_from_slice(&[-12., 12.]);
    } else {
        notes[1] = [-12., 2., 3., 4., 5., 7., 9., 10., 11., 12.][chord];
    }
    notes
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Sympathetic {
    strings: [StringLoop; STRINGS],
    frequencies: [f32; STRINGS],
    lfo: [[f32; 2]; STRINGS],
    coefficient: [f32; STRINGS],
    exciter: Filter,
    plucker: Plucker,
    input_dc: [f32; 2],
    seed: u32,
    until_update: u32,
    gate: f32,
    peak: f32,
    strike_cutoff: f32,
}

impl Sympathetic {
    pub(super) fn reset(&mut self, ctx: &mut ProcessCtx<'_>) {
        *self = Self::zeroed();
        let rate = ctx.audio.sample_rate as f32;
        self.seed = 0x21;
        self.peak = 0.5;
        for (i, string) in self.strings.iter_mut().enumerate() {
            string.start(rate);
            self.frequencies[i] = 220. / rate;
            let f = (0.25 - LFO_HZ[i] * control_period(rate) as f32 / rate).abs();
            self.coefficient[i] = 16. * f * (1. - 2. * f);
            self.lfo[i] = [0.5, self.coefficient[i] * 0.25];
        }
        ctx.aux.f32_mut().fill(0.);
    }

    fn configure(&mut self, patch: &Patch, period: usize) {
        let excitation_brightness = patch.brightness * (2. - patch.brightness);
        self.strike_cutoff =
            (patch.frequency * semitones_to_ratio((excitation_brightness - 0.5) * 96.)).min(0.499);
        let (cutoff, q) = if patch.internal {
            (self.strike_cutoff, 1.5)
        } else {
            (
                (0.4 * semitones_to_ratio((excitation_brightness - 1.) * 108.)).min(0.499),
                0.8,
            )
        };
        self.exciter.configure(dirty_cutoff(cutoff), q);
        let root = 12. * (patch.frequency * patch.rate / 440.).log2();
        let tuning = tuning(1, patch.chord, patch.structure, 0.);
        for (i, interval) in tuning.into_iter().enumerate() {
            let [y0, y1] = self.lfo[i];
            self.lfo[i] = [self.coefficient[i] * y0 - y1, y0];
            let mut brightness = patch.brightness;
            let mut position = patch.position;
            let mut damping = patch.damping;
            let mut glide = 1.;
            if i > 0 && patch.internal {
                brightness *= 2. - brightness;
                brightness *= 2. - brightness;
                damping = 0.7 + damping * 0.27;
                position += (y0 + 0.5) * 0.9 * (0.5 - (0.5 - position).abs());
                glide = semitones_to_ratio((brightness - 1.) * 36.);
            }
            damping += i as f32 / STRINGS as f32 * (0.95 - damping);
            let tuned = 440. / patch.rate * semitones_to_ratio(root + interval);
            self.frequencies[i] += glide * (tuned - self.frequencies[i]);
            self.strings[i].configure(
                patch.rate,
                StringSettings {
                    frequency: self.frequencies[i],
                    brightness,
                    damping,
                    position,
                    dispersion: 0.,
                },
                period,
                |octaves| semitones_to_ratio(octaves * 12.),
            );
        }
    }

    pub(super) fn render(&mut self, ctx: &mut ProcessCtx<'_>, chord: Option<u32>) {
        let rate = ctx.audio.sample_rate as f32;
        let control = |i, fallback| {
            let value = ctx.ins.control(i);
            if value.is_finite() {
                value
            } else {
                fallback
            }
        };
        let patch = Patch {
            rate,
            frequency: control(2, 220.).clamp(8., 16000.) / rate,
            structure: control(3, 0.25).clamp(0., 1.),
            chord,
            brightness: control(4, 0.5).clamp(0., 1.),
            damping: control(5, 0.3).clamp(0., 1.),
            position: control(6, 0.25).clamp(0., 1.),
            internal: control(8, 1.) >= 0.5,
        };
        let period = control_period(rate);
        let excitation_input = ctx.ins.audio(0);
        let excitation_dc = ctx.ins.control(0);
        let gates = ctx.ins.audio(1);
        let gate_dc = ctx.ins.control(1);
        let lines = ctx.aux.cast_mut::<[f32; LINE_LENGTH]>();
        let count = lines.len().min(STRINGS);
        let lines = &mut lines[..count];
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return;
        };
        if lines.len() != STRINGS {
            out.fill(0.);
            aux.fill(0.);
            return;
        }
        for (frame, (main, other)) in out.iter_mut().zip(aux).enumerate() {
            if self.until_update == 0 {
                self.configure(&patch, period);
                self.until_update = period as u32;
            }
            self.until_update -= 1;
            let gate = gates.get(frame).copied().unwrap_or(gate_dc);
            if patch.internal && gate > 0. && self.gate <= 0. {
                self.plucker
                    .trigger(patch.frequency, self.strike_cutoff, patch.position);
            }
            self.gate = gate;
            let sample = excitation_input
                .get(frame)
                .copied()
                .unwrap_or(excitation_dc);
            let mut excitation = self
                .exciter
                .tick(if sample.is_finite() {
                    sample * 0.25
                } else {
                    0.
                })
                .1;
            if patch.internal {
                excitation += self.plucker.tick(&mut self.seed);
            }
            let excitation = dc_block(excitation, &mut self.input_dc, 1. - 10. / rate);
            let mut coupled = excitation;
            let mut mix = [0.; 2];
            for (i, (string, line)) in self.strings.iter_mut().zip(lines.iter_mut()).enumerate() {
                let pair = string.tick(line, coupled, |line, head, delay, _| {
                    hermite(line, head, delay)
                });
                mix[0] += pair[0];
                mix[1] += pair[1];
                if i == 0 && patch.internal {
                    coupled = 0.2 / STRINGS as f32 * (pair[0] - pair[1]);
                }
            }
            [*main, *other] = crate::dsp::limit_pickups(mix, &mut self.peak, 1.);
        }
    }
}

struct Patch {
    rate: f32,
    frequency: f32,
    structure: f32,
    chord: Option<u32>,
    brightness: f32,
    damping: f32,
    position: f32,
    internal: bool,
}

// Rings updates tuning and the pickup oscillators every 24 samples at 48 kHz.
fn control_period(rate: f32) -> usize {
    (rate * 0.0005).round().max(1.) as usize
}

#[cfg(test)]
#[path = "../../../tests/it/rings_chord_table.rs"]
mod chord_tests;
