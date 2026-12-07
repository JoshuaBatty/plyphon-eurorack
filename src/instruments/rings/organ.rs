//! Rings' chord string synth, with alternating stereo stops and six effects.

use crate::dsp::{
    filter::{dirty_tangent, Filter},
    lookup_pitch_ratio as ratio, reverb, table, FM_SINE,
};
use bytemuck::{Pod, Zeroable};

const BLOCK: usize = 24;
const REGISTRATION: [[f32; 6]; 11] = [
    [1., 0., 0., 0., 0., 0.],
    [1., 1., 0., 0., 0., 0.],
    [1., 0., 1., 0., 0., 0.],
    [1., 0.1, 0., 0., 1., 0.],
    [1., 0.5, 1., 0., 1., 0.],
    [1.; 6],
    [0., 1., 1., 1., 1., 0.],
    [0., 0.5, 1., 0., 1., 0.],
    [0., 0., 1., 0., 1., 0.],
    [0., 0., 0., 0., 1., 0.],
    [0., 0., 0., 0., 0., 1.],
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Oscillator {
    phase: f32,
    previous: [f32; 3],
    next: [f32; 2],
    filter: f32,
    high: u32,
}

impl Oscillator {
    fn render(
        &mut self,
        frequency: f32,
        mut square: f32,
        saw: f32,
        fundamental: bool,
        out: &mut [f32; BLOCK],
    ) {
        if frequency >= 0.25 {
            return;
        }
        if frequency >= 0.17 {
            square *= 1. - (frequency - 0.17) * 12.5;
        }
        let targets = [frequency, square, saw];
        let step: [f32; 3] =
            std::array::from_fn(|i| (targets[i] - self.previous[i]) / BLOCK as f32);
        for x in out {
            let f = if fundamental {
                self.previous[0] += step[0];
                self.previous[0]
            } else {
                frequency
            };
            self.phase += f;
            let [mut pulse, mut ramp] = self.next;
            self.next = [0.; 2];
            if self.high == 0 && self.phase >= 0.5 {
                let t = (self.phase - 0.5) / f;
                pulse += 0.5 * t * t;
                self.next[0] -= 0.5 * (1. - t) * (1. - t);
                self.high = 1;
            }
            if self.phase >= 1. {
                self.phase -= 1.;
                let t = self.phase / f;
                let a = 0.5 * t * t;
                let b = 0.5 * (1. - t) * (1. - t);
                pulse -= a;
                ramp -= a;
                self.next[0] += b;
                self.next[1] += b;
                self.high = 0;
            }
            self.next[0] += f32::from(self.phase >= 0.5);
            self.next[1] += self.phase;
            pulse = if fundamental {
                4. * (pulse - 0.5)
            } else {
                2. * pulse - 1.
            };
            self.filter += f * 2. * (pulse - self.filter);
            let stop = if fundamental {
                self.filter
            } else {
                (pulse - self.filter) * 0.5
            };
            self.previous[1] += step[1];
            self.previous[2] += step[2];
            *x += stop * self.previous[1] + (2. * ramp - 1.) * self.previous[2];
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Group {
    tonic: f32,
    chord: u32,
    segment: u32,
    phase: f32,
    start: f32,
    level: f32,
}

impl Group {
    fn envelope(&mut self, hit: bool, attack: f32, decay: f32) -> f32 {
        if hit {
            self.start = if self.segment == 2 { 0. } else { self.level };
            self.segment = 0;
            self.phase = 0.;
        } else if self.phase >= 1. {
            self.start = if self.segment == 0 { 1. } else { 0. };
            self.segment += 1;
            self.phase = 0.;
        }
        match self.segment {
            0 => {
                self.level = self.start + (1. - self.start) * self.phase;
                self.phase += attack;
            }
            1 => {
                let t = 1. - self.phase;
                self.level = self.start + (0. - self.start) * (1. - (t * t) * (t * t));
                self.phase += decay;
            }
            _ => self.level = 0.,
        }
        self.level
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Organ {
    voices: [[Oscillator; 3]; 12],
    groups: [Group; 4],
    lanes: [[f32; BLOCK]; 2],
    formants: [Filter; 3],
    phases: [[f32; 2]; 2],
    heads: [u32; 2],
    group_count: u32,
    active: u32,
    delay: u32,
    fx: u32,
    position: f32,
}

impl Organ {
    pub(super) fn init(&mut self) {
        self.fx = 4;
        self.group_count = 1;
        for osc in self.voices.iter_mut().flatten() {
            osc.previous[0] = 0.01;
        }
        for group in &mut self.groups {
            group.segment = 2;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn block(
        &mut self,
        count: usize,
        chord: u32,
        tonic: f32,
        note: f32,
        stable_note: f32,
        hit: bool,
        brightness: f32,
        damping: f32,
    ) {
        let old = self.group_count as usize;
        for i in old..count {
            self.groups[i].tonic = self.groups[0].tonic + i as f32 * 0.01;
        }
        self.group_count = count as u32;
        if self.active >= self.group_count {
            self.active = 0;
        }
        if hit {
            self.groups[self.active as usize].tonic = stable_note;
            self.active = (self.active + 1) % self.group_count;
            self.delay = 3;
        }
        if self.delay > 0 {
            self.delay -= 1;
        } else {
            self.groups[self.active as usize].tonic = note;
            self.groups[self.active as usize].chord = chord;
        }
        let attack = 1. / (ratio((damping - 0.5).max(0.) * 2. * 96.) * 0.005 * 2000.);
        let decay = 1. / (ratio(damping * 84.) * 0.180 * 2000.);
        let drone = ((damping - 0.98) * 55.).clamp(0., 1.);
        let r = brightness * 9.999;
        let stops: [f32; 6] = std::array::from_fn(|i| {
            let a = REGISTRATION[r as usize][i];
            a + (REGISTRATION[r as usize + 1][i] - a) * r.fract()
        });
        let total: f32 = stops.iter().sum();
        let size = (12 / count).min(8);
        self.lanes.fill([0.; BLOCK]);
        for (i, group) in self.groups[..count].iter_mut().enumerate() {
            let level = group.envelope(hit && i == self.active as usize, attack, decay);
            let gain = (level + (1. - level) * drone) * 0.25;
            let registration = stops.map(|x| gain * x / total);
            let offsets = &CHORDS[count - 1][group.chord as usize][..size];
            for (j, &offset) in offsets.iter().enumerate() {
                let mut f = ratio(group.tonic + tonic + offset - 69.) * (440. / 48000.);
                let mut amplitudes = registration.map(|x| {
                    if (0. ..=17.).contains(&offset) {
                        x
                    } else {
                        0.7 * x
                    }
                });
                let n = if count >= 2 && j < 2 {
                    amplitudes[2] += amplitudes[4];
                    amplitudes[3] += amplitudes[5];
                    2
                } else {
                    3
                };
                let out = &mut self.lanes[1 - ((i + j) & 1)];
                for k in 0..n {
                    self.voices[i * size + j][k].render(
                        f,
                        amplitudes[2 * k],
                        amplitudes[2 * k + 1],
                        k == 0,
                        out,
                    );
                    f *= 2.;
                }
            }
        }
    }

    pub(super) fn effect(
        &mut self,
        fx: u32,
        position: f32,
        memory: &mut [i16],
        room: &mut reverb::Reverb,
    ) {
        if self.fx % 3 != fx % 3 {
            room.clear(memory);
        }
        self.fx = fx;
        self.position = position;
        if fx == 0 || fx == 3 {
            const VOWELS: [[f32; 3]; 5] = [
                [700., 1100., 2400.],
                [500., 1300., 1700.],
                [400., 2000., 2500.],
                [600., 800., 2400.],
                [300., 900., 2200.],
            ];
            let vowel = position * 3.999;
            for (i, filter) in self.formants.iter_mut().enumerate() {
                let a = VOWELS[vowel as usize][i];
                let f = a + (VOWELS[vowel as usize + 1][i] - a) * vowel.fract();
                let (shift, q) = if fx == 0 { (1., 25.) } else { (1.1, 10.) };
                filter.configure(dirty_tangent(f * shift / 48000.), q);
            }
        }
    }

    pub(super) fn sample(
        &mut self,
        frame: usize,
        input: f32,
        room: &mut reverb::Reverb,
        memory: &mut [i16],
    ) -> [f32; 2] {
        let dry = [input + self.lanes[0][frame], input + self.lanes[1][frame]];
        let pos = self.position;
        let [l, r] = match self.fx {
            0 | 3 => {
                let mut pair = [0.; 2];
                for (i, filter) in self.formants.iter_mut().enumerate() {
                    let x = filter.tick(dry[0] + dry[1]).0;
                    let pan = i as f32 * 0.3 + 0.2;
                    pair[0] += x * pan * 0.5;
                    pair[1] += x * (1. - pan) * 0.5;
                }
                pair
            }
            2 | 5 => {
                let (time, lp) = if self.fx == 2 {
                    (0.5 + 0.49 * pos, 0.3)
                } else {
                    (0.3 + 0.6 * pos, 0.6)
                };
                let wet = room.tick(
                    reverb::Model::Rings,
                    memory,
                    (dry[0] + dry[1]) * 0.2,
                    time,
                    lp,
                );
                std::array::from_fn(|i| dry[i] + (wet[i] - dry[i]) * (pos * 0.5))
            }
            _ => self.modulated_delay(dry, memory),
        };
        [l, -r]
    }

    fn modulated_delay(&mut self, dry: [f32; 2], memory: &mut [i16]) -> [f32; 2] {
        let ensemble = self.fx == 4;
        let k = usize::from(ensemble);
        let mask = if ensemble { 4095 } else { 2047 };
        let rates = if ensemble {
            [1.57e-5, 1.37e-4]
        } else {
            [4.17e-6, 5.417e-6]
        };
        let phase = &mut self.phases[k];
        for (p, r) in phase.iter_mut().zip(rates) {
            *p = (*p + r).fract();
        }
        self.heads[k] = self.heads[k].wrapping_sub(1) & mask;
        let head = self.heads[k] as usize;
        if ensemble {
            memory[head] = (dry[0] * 32768.) as i16;
            memory[(head + 2048) & mask as usize] = (dry[1] * 32768.) as i16;
        } else {
            memory[head] = ((dry[0] * 0.5 + dry[1] * 0.5) * 32768.) as i16;
        }
        let read = |base: usize, delay: f32| {
            let i = head + base + delay as usize;
            let a = f32::from(memory[i & mask as usize]) / 32768.;
            let b = f32::from(memory[(i + 1) & mask as usize]) / 32768.;
            a + (b - a) * delay.fract()
        };
        let pos = self.position;
        let (wet, amount) = if ensemble {
            let depth = (0.2 + 0.8 * pos * pos) * 128.;
            let tap = |offset: usize| {
                let s =
                    phase.map(|p| table(FM_SINE, (((p * 4096.) as usize + offset) & 4095) as f32));
                s[0] * depth + s[1] * (depth * 0.1) + 1024.
            };
            let [a, b, c] = [0, 1365, 2730].map(tap);
            (
                [
                    read(0, a) * 0.33 + read(0, b) * 0.33 + read(2048, c) * 0.33,
                    read(2048, a) * 0.33 + read(2048, b) * 0.33 + read(0, c) * 0.33,
                ],
                pos * (2. - pos),
            )
        } else {
            let depth = (0.15 + 0.5 * pos) * 384.;
            let s = |i: usize, offset: f32| {
                table(FM_SINE, ((phase[i] + offset).fract()) * 4096.) * depth
            };
            (
                [
                    read(0, s(0, 0.) + 1200.) * 0.5 + read(0, s(1, 0.) + 800.) * 0.5,
                    read(0, s(0, 0.25) + 800.) * 0.5 + read(0, s(1, 0.25) + 1200.) * 0.5,
                ],
                pos,
            )
        };
        std::array::from_fn(|i| wet[i] * amount + dry[i] * (1. - amount * 0.5))
    }
}

// String synth chord voicings by Bryan Noll, arranged by voice-group count.
const CHORDS: [[[f32; 8]; 11]; 4] = [
    [
        [-12.0, -0.01, 0.0, 0.01, 0.02, 11.99, 12.0, 24.0],
        [-12.0, -5.01, -5.0, 0.0, 7.0, 12.0, 19.0, 24.0],
        [-12.0, -5.0, 0.0, 5.0, 7.0, 12.0, 17.0, 24.0],
        [-12.0, -5.0, 0.0, 0.01, 3.0, 12.0, 19.0, 24.0],
        [-12.0, -5.01, -5.0, 0.0, 3.0, 10.0, 19.0, 24.0],
        [-12.0, -5.0, 0.0, 3.0, 10.0, 14.0, 19.0, 24.0],
        [-12.0, -5.01, -5.0, 0.0, 3.0, 10.0, 17.0, 24.0],
        [-12.0, -5.0, 0.0, 2.0, 9.0, 16.0, 19.0, 24.0],
        [-12.0, -5.0, 0.0, 4.0, 11.0, 14.0, 19.0, 24.0],
        [-12.0, -5.0, 0.0, 4.0, 7.0, 11.0, 19.0, 24.0],
        [-12.0, -5.0, 0.0, 4.0, 7.0, 12.0, 19.0, 24.0],
    ],
    [
        [-12.0, -0.01, 0.0, 0.01, 12.0, 12.01, 0., 0.],
        [-12.0, -5.01, -5.0, 0.0, 7.0, 12.0, 0., 0.],
        [-12.0, -5.0, 0.0, 5.0, 7.0, 12.0, 0., 0.],
        [-12.0, -5.0, 0.0, 0.01, 3.0, 12.0, 0., 0.],
        [-12.0, -5.01, -5.0, 0.0, 3.0, 10.0, 0., 0.],
        [-12.0, -5.0, 0.0, 3.0, 10.0, 14.0, 0., 0.],
        [-12.0, -5.0, 0.0, 3.0, 10.0, 17.0, 0., 0.],
        [-12.0, -5.0, 0.0, 2.0, 9.0, 16.0, 0., 0.],
        [-12.0, -5.0, 0.0, 4.0, 11.0, 14.0, 0., 0.],
        [-12.0, -5.0, 0.0, 4.0, 7.0, 11.0, 0., 0.],
        [-12.0, -5.0, 0.0, 4.0, 7.0, 12.0, 0., 0.],
    ],
    [
        [-12.0, 0.0, 0.01, 12.0, 0., 0., 0., 0.],
        [-12.0, 6.99, 7.0, 12.0, 0., 0., 0., 0.],
        [-12.0, 5.0, 7.0, 12.0, 0., 0., 0., 0.],
        [-12.0, 3.0, 11.99, 12.0, 0., 0., 0., 0.],
        [-12.0, 3.0, 9.99, 10.0, 0., 0., 0., 0.],
        [-12.0, 3.0, 10.0, 14.0, 0., 0., 0., 0.],
        [-12.0, 3.0, 10.0, 17.0, 0., 0., 0., 0.],
        [-12.0, 2.0, 9.0, 16.0, 0., 0., 0., 0.],
        [-12.0, 4.0, 11.0, 14.0, 0., 0., 0., 0.],
        [-12.0, 4.0, 7.0, 11.0, 0., 0., 0., 0.],
        [-12.0, 4.0, 7.0, 12.0, 0., 0., 0., 0.],
    ],
    [
        [0.0, 0.01, 12.0, 0., 0., 0., 0., 0.],
        [0.0, 7.0, 12.0, 0., 0., 0., 0., 0.],
        [5.0, 7.0, 12.0, 0., 0., 0., 0., 0.],
        [0.0, 3.0, 12.0, 0., 0., 0., 0., 0.],
        [0.0, 3.0, 10.0, 0., 0., 0., 0., 0.],
        [3.0, 10.0, 14.0, 0., 0., 0., 0., 0.],
        [3.0, 10.0, 17.0, 0., 0., 0., 0., 0.],
        [2.0, 9.0, 16.0, 0., 0., 0., 0., 0.],
        [4.0, 11.0, 14.0, 0., 0., 0., 0., 0.],
        [4.0, 7.0, 11.0, 0., 0., 0., 0., 0.],
        [4.0, 7.0, 12.0, 0., 0., 0., 0., 0.],
    ],
];
