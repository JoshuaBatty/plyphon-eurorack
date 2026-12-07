//! Two alternating six-operator FM voices and three 32-preset factory banks.

mod dx_units;
mod envelope;
mod lfo;
mod patch;
mod voice;
use super::{
    block::{Parameters, SIZE},
    soft_clip, HARDWARE_RATE,
};
use bytemuck::{Pod, Zeroable};

const FACTORY: &[u8; 12288] = include_bytes!("../tables/fm-banks.syx");

fn ratio_safe(mut semitones: f32) -> f32 {
    let mut scale = 1.;
    while semitones > 120. {
        semitones -= 120.;
        scale *= 1024.;
    }
    while semitones < -120. {
        semitones += 120.;
        scale /= 1024.;
    }
    scale * crate::dsp::lookup_pitch_ratio(semitones)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SixOp {
    voices: [voice::Voice; 2],
    carry: [f32; SIZE],
    active: u32,
    rendering: u32,
    patch: i32,
}

impl SixOp {
    pub(super) fn init(&mut self) {
        *self = Self::zeroed();
        for v in &mut self.voices {
            v.init();
        }
        self.active = 1;
    }
    pub(super) fn reload(&mut self) {
        for voice in &mut self.voices {
            voice.index = -1;
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill(
        &mut self,
        p: &Parameters,
        bank: usize,
        user: Option<&[u8; 4096]>,
        strike: bool,
        high: bool,
        accent: f32,
        seed: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let data = user.map_or(&FACTORY[bank * 4096..][..4096], |u| u.as_slice());
        let v = p.harmonics * 1.02 * 32. - 0.5;
        let bias = if v > self.patch as f32 { -0.005 } else { 0.005 };
        self.patch = ((v + bias + 0.5) as i32).clamp(0, 31);
        if p.patched {
            if strike {
                self.active ^= 1;
                let voice = &mut self.voices[self.active as usize];
                voice.load(self.patch, data);
                voice.lfo.reset();
            }
            let v = &mut self.voices[self.active as usize];
            v.note = p.note;
            v.velocity = accent;
            v.time = p.morph;
            v.lfo.step(seed, SIZE as f32);
            let active_patch = v.index;
            let mods = v.lfo_modulation();
            for v in &mut self.voices {
                v.modulation = if v.index != active_patch {
                    v.lfo.step(seed, SIZE as f32);
                    v.lfo_modulation()
                } else {
                    mods
                };
            }
        } else {
            self.voices[0]
                .lfo
                .scrub(seed, 2. * HARDWARE_RATE as f32 * p.morph);
            for v in &mut self.voices {
                v.load(self.patch, data);
                v.note = p.note;
                v.velocity = accent;
                v.time = p.morph;
            }
            let mods = self.voices[0].lfo_modulation();
            for v in &mut self.voices {
                v.modulation = mods;
            }
        }
        self.rendering ^= 1;
        let mut temp = [0.; SIZE * 2];
        temp[..SIZE].copy_from_slice(&self.carry);
        let sustain = !p.patched && self.rendering == 0;
        let gate = p.patched && high && self.rendering == self.active;
        self.voices[self.rendering as usize].render(sustain, gate, p.timbre, &mut temp);
        let [main, aux] = lanes;
        for ((a, b), x) in main.iter_mut().zip(aux).zip(temp) {
            *a = soft_clip(x * 0.25);
            *b = *a;
        }
        self.carry.copy_from_slice(&temp[SIZE..]);
    }
}
