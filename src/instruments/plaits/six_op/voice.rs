//! Six sine operators, their four-stage envelopes and two-sample feedback.

use super::super::{
    block::{A0, SIZE},
    HARDWARE_RATE, SINE,
};
use super::{dx_units::*, envelope::Envelope, lfo::Lfo, patch::Patch, ratio_safe};
use bytemuck::{Pod, Zeroable};

// Keep the full 23-bit fractional phase. Adding it to the f32 table index
// first loses precision inside feedback loops at high operator levels.
fn operator_sine(phase: u32, pm: f32) -> f32 {
    let offset = ((pm + 32.) * (4294967296. / 64.)) as u32;
    let phase = phase.wrapping_add(offset.wrapping_mul(64));
    let i = (phase >> 23) as usize * 4;
    let a = f32::from_le_bytes(SINE[i..i + 4].try_into().unwrap());
    let b = f32::from_le_bytes(SINE[i + 4..i + 8].try_into().unwrap());
    a + (b - a) * ((phase << 9) as f32 / 4294967296.)
}

const ALG: &[u8; 192] = include_bytes!("../tables/fm-algorithms.u8");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Voice {
    pub lfo: Lfo,
    patch: Patch,
    pub index: i32,
    dirty: u32,
    gate: u32,
    pub note: f32,
    pub velocity: f32,
    pub time: f32,
    pitch: Envelope,
    amp: [Envelope; 6],
    ratio: [f32; 6],
    headroom: [f32; 6],
    played_note: f32,
    normalized_velocity: f32,
    phase: [u32; 6],
    amplitude: [f32; 6],
    feedback: [f32; 2],
    pub modulation: [f32; 2],
}

impl Voice {
    pub fn init(&mut self) {
        *self = Self::zeroed();
        self.index = -1;
        self.note = 48.;
        self.velocity = 0.5;
        self.time = 0.5;
        self.played_note = 48.;
        self.normalized_velocity = 10.;
        self.lfo.init(HARDWARE_RATE as f32);
        let scale = 44100. * (1. / HARDWARE_RATE as f32);
        self.pitch.init(scale);
        for e in &mut self.amp {
            e.init(scale);
        }
    }
    pub fn load(&mut self, index: i32, bank: &[u8]) {
        if self.index != index {
            self.index = index;
            self.patch.unpack(&bank[index as usize * 128..][..128]);
            self.lfo.set(&self.patch.modulations);
            self.dirty = 1;
        }
    }
    pub fn lfo_modulation(&self) -> [f32; 2] {
        [self.lfo.pitch_mod(), self.lfo.amp_mod()]
    }
    fn setup(&mut self) {
        let p = &self.patch;
        self.pitch
            .set_pitch(&p.pitch_envelope.rate, &p.pitch_envelope.level);
        for (i, op) in p.op.iter().enumerate() {
            let level = operator_level(op.level);
            self.amp[i].set_operator(&op.envelope.rate, &op.envelope.level, level);
            self.headroom[i] = (127 - level) as f32;
            self.ratio[i] = frequency_ratio(op) * if op.mode == 0 { 1. } else { -1. };
        }
        self.dirty = 0;
    }
    pub fn render(
        &mut self,
        sustain: bool,
        gate: bool,
        brightness: f32,
        out: &mut [f32; SIZE * 2],
    ) {
        if self.index < 0 {
            return;
        }
        // Patch setup occupies one scheduled voice render in the original engine.
        if self.dirty != 0 {
            self.setup();
            return;
        }
        let rate = out.len() as f32;
        let attack = pow_2_fast((0.5 - self.time) * 8., 1);
        let release = pow_2_fast(-(self.time - 0.3).abs() * 8., 1);
        let duration = 1.5 * HARDWARE_RATE as f32;
        let sample = duration * self.time;
        let pitch = if sustain {
            self.pitch.render_at_sample::<false>(sample, duration)
        } else {
            self.pitch.render::<false>(gate, rate, attack, release)
        };
        let f0 = A0 * 0.25 * ratio_safe(self.note - 9. + (pitch + self.modulation[0]) * 12.);
        let struck = gate && self.gate == 0;
        self.gate = u32::from(gate);
        if sustain || struck {
            self.played_note = self.note;
            self.normalized_velocity = normalize_velocity(self.velocity);
        }
        if struck && self.patch.reset_phase != 0 {
            self.phase.fill(0);
        }
        let ops = &ALG[self.patch.algorithm as usize * 6..][..6];
        let mut frequency = [0; 6];
        let mut step = [0.; 6];
        for (i, op) in self.patch.op.iter().enumerate() {
            let f = self.ratio[i]
                * if self.ratio[i] < 0. {
                    -1. / HARDWARE_RATE as f32
                } else {
                    f0
                };
            frequency[i] = (f.min(0.5) * 4294967296.) as u32;
            let scaling = rate_scaling(self.played_note, op.rate_scaling);
            let mut level = if sustain {
                self.amp[i].render_at_sample::<true>(sample, duration)
            } else {
                self.amp[i].render::<true>(gate, rate * scaling, attack, release)
            };
            let bias = if ops[i] & 3 != 0 {
                (brightness - 0.5) * 32.
            } else {
                0.
            };
            level += 0.125
                * (keyboard_scaling(self.played_note, &op.keyboard_scaling)
                    + self.normalized_velocity * op.velocity_sensitivity as f32
                    + bias)
                    .min(self.headroom[i]);
            let log = amp_mod_sensitivity(op.amp_mod_sensitivity) * self.modulation[1] - 1.;
            let amplitude = pow_2_fast(-14. + level * (1. - pow_2_fast(6.4 * log, 2)), 2);
            step[i] = (amplitude.min(4.) - self.amplitude[i]) * (1. / rate);
        }
        let feedback = if self.patch.feedback == 0 {
            0.
        } else {
            (1 << self.patch.feedback) as f32 / 512.
        };
        for sample in out {
            let mut buses = [*sample, 0., 0.];
            for i in 0..6 {
                let op = ops[i];
                let pm = match (op >> 4) & 3 {
                    0 => 0.,
                    3 => (self.feedback[0] + self.feedback[1]) * feedback,
                    from => buses[from as usize],
                };
                self.phase[i] = self.phase[i].wrapping_add(frequency[i]);
                let value = operator_sine(self.phase[i], pm) * self.amplitude[i];
                self.amplitude[i] += step[i];
                if op & 64 != 0 {
                    self.feedback = [value, self.feedback[0]];
                }
                let dest = (op & 3) as usize;
                if op & 4 != 0 {
                    buses[dest] += value;
                } else {
                    buses[dest] = value;
                }
            }
            *sample = buses[0];
        }
    }
}
