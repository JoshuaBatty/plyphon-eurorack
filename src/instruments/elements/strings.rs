//! Elements string resonators, chord tuning and stereo pickup mix.

use super::{
    body::{Settings, RATE},
    sources::Sources,
};
use crate::dsp::{
    delay::dc_block,
    lookup_pitch_ratio,
    string_loop::{Dispersion, StringLoop, StringSettings, LINE_LENGTH},
};
use bytemuck::{Pod, Zeroable};

const CHORDS: [[f32; 5]; 11] = [
    [0., -12., 0., 0.01, 12.],
    [0., -12., 3., 7., 10.],
    [0., -12., 3., 7., 12.],
    [0., -12., 3., 7., 14.],
    [0., -12., 3., 7., 17.],
    [0., -12., 7., 12., 19.],
    [0., -12., 4., 7., 17.],
    [0., -12., 4., 7., 14.],
    [0., -12., 4., 7., 12.],
    [0., -12., 4., 7., 11.],
    [0., -12., 5., 7., 12.],
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StringVoice {
    line: [f32; LINE_LENGTH],
    delay: StringLoop,
    dispersion: Dispersion,
    noise: [f32; 16],
    index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Strings {
    voices: [StringVoice; 5],
    dc: [f32; 2],
    chord: f32,
}

impl Strings {
    pub(super) fn reset(&mut self) {
        bytemuck::bytes_of_mut(self).fill(0);
        for voice in &mut self.voices {
            voice.delay.start(RATE);
            voice.dispersion.bridge_pole = 1. - 20. / RATE;
        }
    }

    pub(super) fn sample(
        &mut self,
        s: Settings,
        sympathetic: bool,
        raw: f32,
        mute: f32,
        tick: u32,
        sources: &mut Sources,
    ) -> [f32; 3] {
        let count = if sympathetic { 5 } else { 1 };
        if tick == 0 {
            let chord = s.geometry * 10.;
            let hysteresis = if chord > self.chord { -0.1 } else { 0.1 };
            self.chord = (chord + hysteresis + 0.5).floor().clamp(0., 10.);
            let structure = if sympathetic {
                (s.brightness - 0.5).max(0.) * -0.4
            } else {
                s.geometry
            };
            let dispersion = if structure < 0.24 {
                (structure - 0.24) * 4.166
            } else {
                (structure - 0.26).max(0.) * 1.35135
            };
            for (voice, transpose) in self.voices[..count]
                .iter_mut()
                .zip(CHORDS[self.chord as usize])
            {
                voice.dispersion.noise_filter = lookup_pitch_ratio((s.brightness - 1.) * 48.);
                voice.delay.configure(
                    RATE,
                    StringSettings {
                        frequency: s.frequency / RATE * lookup_pitch_ratio(transpose),
                        brightness: s.brightness,
                        damping: (s.damping - mute).max(0.),
                        position: s.position,
                        dispersion,
                    },
                    16,
                    |octaves| lookup_pitch_ratio(octaves * 12.),
                );
                // The original consumes all noise for one string before the next.
                for x in &mut voice.noise[..voice.delay.source_ticks(16)] {
                    *x = sources.string_noise();
                }
                voice.index = 0;
            }
        }
        let raw = dc_block(raw, &mut self.dc, 1. - 10. / RATE) * (1. / count as f32);
        let mut pickups = [0.; 2];
        for voice in &mut self.voices[..count] {
            let [a, b] = voice
                .delay
                .tick(&mut voice.line, raw, |line, head, delay, dispersion| {
                    let noise = voice.noise[voice.index as usize];
                    voice.index += 1;
                    voice
                        .dispersion
                        .feedback(line, head, delay, dispersion, noise)
                });
            pickups[0] += a;
            pickups[1] += b;
        }
        [raw, pickups[0] - pickups[1], pickups[0] + pickups[1]]
    }
}
