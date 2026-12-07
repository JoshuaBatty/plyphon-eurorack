//! Braids' resonant kick and snare, and its six-oscillator metallic cymbal.
use super::digital::{cutoff, increment, unsigned_wave};
use bytemuck::{Pod, Zeroable};

pub(super) const KICK: u32 = 41;
const CYMBAL: u32 = 42;

fn damping(resonance: i32) -> i32 {
    unsigned_wave(
        include_bytes!("tables/damp.u16le"),
        (resonance as u32) << 17,
    )
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Pulse {
    state: u32,
    countdown: u32,
    level: i32,
}

impl Pulse {
    fn trigger(&mut self, delay: u32, level: i32) {
        self.countdown = delay + 1;
        self.level = level;
    }

    fn process(&mut self, decay: u32) -> i32 {
        self.state = self.state.wrapping_mul(decay) >> 12;
        if self.countdown != 0 {
            self.countdown -= 1;
            if self.countdown == 0 {
                self.state += self.level.unsigned_abs();
            }
        }
        if self.level < 0 {
            -(self.state as i32)
        } else {
            self.state as i32
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Filter {
    low: i32,
    band: i32,
}

impl Filter {
    fn process(
        &mut self,
        input: i32,
        mut f: i32,
        mut damp: i32,
        punch: bool,
        high_pass: bool,
    ) -> i32 {
        if punch {
            let signal = if self.low > 4096 { self.low } else { 2048 };
            f += ((signal >> 4) * ((24000 * 24000) >> 24)) >> 9;
            damp += (signal - 2048) >> 3;
        }
        let notch = input - ((self.band * damp) >> 15);
        self.low = (self.low + (f.wrapping_mul(self.band) >> 15)).clamp(-32767, 32767);
        let high = notch - self.low;
        self.band = (self.band + (f.wrapping_mul(high) >> 15)).clamp(-32767, 32767);
        if high_pass {
            high
        } else {
            self.band
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Drums {
    pulse: [Pulse; 4],
    filter: [Filter; 3],
    cutoff: [i32; 3],
    damp: [i32; 3],
    tone: i32,
    low: i32,
    excitation: i32,
    snare_decay: u32,
    gain: [i32; 2],
    phase: [u32; 7],
    increments: [u32; 6],
    metallic_noise: u32,
}

impl Drums {
    pub(super) fn update(&mut self, model: u32, pitch: i32, timbre: i32, color: i32, strike: bool) {
        match model {
            KICK => {
                if strike {
                    self.pulse[0].trigger(0, 275251);
                    self.pulse[1].trigger(48, -13763);
                    self.pulse[2].trigger(192, 18000);
                }
                let decay = (65535 - 2 * timbre) as u32;
                let squared = (decay * decay) >> 16;
                self.damp[0] = damping(32640 - ((squared * decay) >> 18) as i32);
                self.cutoff[0] = cutoff(pitch);
                self.cutoff[1] = cutoff(pitch + (17 << 7));
                let tone = (color * color) >> 15;
                self.tone = 128 + (((tone * tone) >> 16) * 3);
            }
            CYMBAL => {
                let base = increment((40 << 7) + (pitch >> 1), 96000.);
                self.increments[0] = base;
                for (step, ratio) in self.increments[1..]
                    .iter_mut()
                    .zip([24273, 12561, 18417, 22452, 31858])
                {
                    *step = (base >> 10).wrapping_mul(ratio) >> 4;
                }
                self.cutoff[0] = cutoff(timbre >> 1);
                self.damp[0] = damping(12000);
                self.damp[1] = damping(2000);
                self.tone = color;
            }
            _ => {
                if strike {
                    let decay = (49152 - pitch + (color - 16384).max(0)).min(65535);
                    self.damp[0] = damping(29000 + (decay >> 5));
                    self.damp[1] = damping(26500 + (decay >> 5));
                    self.snare_decay = 4092 + (decay as u32 >> 14);
                    self.pulse[0].trigger(0, 15 * 32768);
                    self.pulse[1].trigger(48, -32768);
                    self.pulse[2].trigger(48, 13107);
                    self.pulse[3].trigger(0, 512 + (color.min(14336) << 1));
                }
                self.damp[2] = damping(2000);
                self.cutoff = [12, 24, 60].map(|offset| cutoff(pitch + (offset << 7)));
                self.gain = [22000 - (timbre >> 1), 22000 + (timbre >> 1)];
            }
        }
    }

    pub(super) fn tick(&mut self, model: u32, frame: u32, seed: &mut u32) -> i32 {
        match model {
            KICK => {
                if frame.is_multiple_of(2) {
                    let mut excitation = self.pulse[0].process(3340);
                    if self.pulse[1].countdown != 0 {
                        excitation += 16384;
                    }
                    self.excitation = excitation + self.pulse[1].process(3072);
                    self.pulse[2].process(4093);
                }
                let f = self.cutoff[usize::from(self.pulse[2].countdown != 0)];
                let body = self.filter[0].process(self.excitation, f, self.damp[0], true, false);
                self.low +=
                    (body + (self.excitation >> 4) - self.low).wrapping_mul(self.tone) >> 15;
                self.low = self.low.clamp(-32767, 32767);
                self.low
            }
            CYMBAL => {
                for (phase, step) in self.phase.iter_mut().zip(self.increments) {
                    *phase = phase.wrapping_add(step);
                }
                let noise_increment = self.increments[0].wrapping_mul(24);
                self.phase[6] = self.phase[6].wrapping_add(noise_increment);
                if self.phase[6] < noise_increment {
                    crate::dsp::bipolar_noise(&mut self.metallic_noise);
                }
                let squares = (self.phase[..6]
                    .iter()
                    .map(|p| (p >> 31) as i32)
                    .sum::<i32>()
                    - 3)
                    * 5461;
                let metal =
                    self.filter[0].process(squares, self.cutoff[0], self.damp[0], false, false);
                let noise = ((self.metallic_noise >> 16) as i32 - 32768) >> 1;
                let hiss = self.filter[1]
                    .process(noise, self.cutoff[0], self.damp[1], false, true)
                    .clamp(-32767, 32767);
                metal + (((hiss - metal) * self.tone) >> 15)
            }
            _ => {
                if frame.is_multiple_of(2) {
                    let mut e1 = self.pulse[0].process(1536) + self.pulse[1].process(3072);
                    if self.pulse[1].countdown != 0 {
                        e1 += 2621;
                    }
                    let mut e2 = self.pulse[2].process(1200);
                    if self.pulse[2].countdown != 0 {
                        e2 += 13107;
                    }
                    crate::dsp::bipolar_noise(seed);
                    let noise = i32::from((*seed >> 16) as i16)
                        .wrapping_mul(self.pulse[3].process(self.snare_decay))
                        >> 15;
                    let mut snare = 0;
                    for (i, e) in [e1, e2].into_iter().enumerate() {
                        let body =
                            self.filter[i].process(e, self.cutoff[i], self.damp[i], false, false);
                        snare += (body + (e >> 4)).wrapping_mul(self.gain[i]) >> 15;
                    }
                    snare +=
                        self.filter[2].process(noise, self.cutoff[2], self.damp[2], false, false);
                    self.excitation = snare.clamp(-32767, 32767);
                }
                self.excitation
            }
        }
    }
}
