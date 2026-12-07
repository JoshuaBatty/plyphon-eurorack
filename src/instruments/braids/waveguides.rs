//! Braids' three plucked strings, bowed bridge and neck, reed bore and flute jet.
use super::{digital::word, saws::delay};
use bytemuck::{Pod, Zeroable};

pub(super) const FIRST: u32 = 44;
const BOW: &[u8] = include_bytes!("tables/bowing-envelope.u16le");
const FRICTION: &[u8] = include_bytes!("tables/bowing-friction.u16le");
const BLOW: &[u8] = include_bytes!("tables/blowing-envelope.u16le");
const FILTER: &[u8] = include_bytes!("tables/flute-filter.u16le");
const JET: &[u8] = include_bytes!("tables/blowing-jet.i16le");

fn random_word(seed: &mut u32) -> u32 {
    crate::dsp::bipolar_noise(seed);
    *seed
}
fn noise_sample(seed: &mut u32) -> i32 {
    i32::from((random_word(seed) >> 16) as i16)
}
fn unsigned(table: &[u8], i: usize) -> i32 {
    i32::from(word(table, i) as u16)
}
fn clip(x: i32) -> i32 {
    x.clamp(-32767, 32767)
}

/// Read a fractional position behind the write head on a power-of-two line.
fn tap(line: &[i16], head: usize, time: u32) -> i32 {
    let i = head.wrapping_sub((time >> 16) as usize);
    let mask = line.len() - 1;
    let a = i32::from(line[i & mask]);
    let b = i32::from(line[i.wrapping_sub(1) & mask]);
    let mix = (time & 65535) as i32;
    (a * (65535 - mix) + b * mix) >> 16
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StringState {
    size: u32,
    shift: u32,
    write: u32,
    fill: u32,
    phase: u32,
    step: u32,
    max_step: u32,
}
impl StringState {
    fn strike(&mut self, step: u32, color: i32) {
        self.shift = 0;
        while ((step as i32) >> self.shift) > (2 << 22) {
            self.shift += 1;
        }
        self.size = 1024 >> self.shift;
        self.write = 0;
        self.step = step;
        self.max_step = step << 1;
        self.fill = (self.size * (8192 + ((3 * color as u32) >> 1))) >> 16;
    }
    fn tick(&mut self, line: &mut [i16], seed: &mut u32, probability: u32, loss: i32) -> i32 {
        if self.fill != 0 {
            self.fill -= 1;
            let i = self.fill as usize;
            let x = (i32::from(line[i]) + 3 * noise_sample(seed)) >> 2;
            line[i] = x as i16;
            return x;
        }
        if self.size == 0 {
            return 0;
        }
        let mask = self.size - 1;
        self.phase = self.phase.wrapping_add(self.step);
        let phase = self.phase >> self.shift;
        let i = (phase >> 22) as usize;
        let stop = ((i as u32) + 2) & mask;
        while self.write != stop {
            let at = self.write as usize;
            self.write = (self.write + 1) & mask;
            if random_word(seed) & 65535 <= probability {
                let mut filtered = (i32::from(line[at]) + i32::from(line[self.write as usize])) / 2;
                if loss != 0 {
                    filtered = (filtered * (32768 - loss)) >> 15;
                }
                line[at] = filtered as i16;
            }
            if at == 0 {
                line[self.size as usize] = line[0];
            }
        }
        let a = i32::from(line[i]);
        let b = i32::from(line[i + 1]);
        i32::from((a + ((b - a).wrapping_mul(((phase >> 6) & 65535) as i32) >> 16)) as i16)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Waveguides {
    strings: [StringState; 3],
    active: u32,
    seed: u32,
    head: u32,
    envelope: u32,
    delay_a: u32,
    delay_b: u32,
    loss: i32,
    probability: u32,
    excitation: i32,
    coefficient: i32,
    low: i32,
    filter: [i32; 2],
    previous: i32,
    pad: u32,
}
impl Waveguides {
    pub(super) fn start(&mut self) {
        self.seed = 0x21;
    }
    pub(super) fn update(
        &mut self,
        line: &mut [i16],
        model: u32,
        pitch: i32,
        step: u32,
        knobs: [i32; 2],
        strike: bool,
    ) {
        let [timbre, color] = knobs;
        let time = delay(pitch);
        match model - FIRST {
            0 => {
                let step = step << 1;
                if strike {
                    self.active = (self.active + 1) % 3;
                    self.strings[self.active as usize].strike(step, color);
                }
                let current = &mut self.strings[self.active as usize];
                current.step = step.min(current.max_step);
                self.probability = if timbre < 16384 {
                    65535
                } else {
                    131072 - ((timbre as u32 >> 3) * 31)
                };
                let loss = i32::from((4096_u32.wrapping_sub(step >> 14)) as i16).max(256);
                self.loss = if timbre < 16384 {
                    (loss * (16384 - timbre)) >> 14
                } else {
                    0
                };
            }
            1 => {
                if strike {
                    line[..5120].fill(0);
                    self.head = 0;
                    self.envelope = 0;
                    self.low = 0;
                    self.filter = [0; 2];
                    self.previous = 0;
                }
                self.excitation = 172 - (timbre >> 8);
                let total = (time >> 1).wrapping_sub(2 << 16);
                self.delay_a = (total >> 8) * (6 + (color as u32 >> 9));
                self.delay_b = total - self.delay_a;
                // Round each reduction as the original total/bridge split does.
                let mut total = total;
                while self.delay_a > (1023 << 16) || self.delay_b > (4095 << 16) {
                    total >>= 1;
                    self.delay_a >>= 1;
                    self.delay_b = total - self.delay_a;
                }
            }
            2 => {
                if strike {
                    line[..2048].fill(0);
                }
                self.delay_a = (time >> 1).wrapping_sub(1 << 16);
                while self.delay_a > (2047 << 16) {
                    self.delay_a >>= 1;
                }
                self.excitation = 28000 - (timbre >> 1);
                let index = ((pitch.max(0) - 8192 + (color >> 1)) >> 7).clamp(0, 127);
                self.coefficient = unsigned(FILTER, index as usize);
            }
            _ => {
                if strike {
                    line[..5120].fill(0);
                    self.envelope = 0;
                    self.low = 0;
                }
                let total = (time << 1).wrapping_sub(2 << 16);
                self.delay_b = (total >> 8) * (48 + (color as u32 >> 10));
                self.delay_a = total - self.delay_b;
                while self.delay_a > (4095 << 16) || self.delay_b > (1023 << 16) {
                    self.delay_a >>= 1;
                    self.delay_b >>= 1;
                }
                self.excitation = 2100 - (timbre >> 4);
                // The public Hz control extends past the last flute body coefficient.
                self.coefficient = unsigned(FILTER, (pitch >> 7).clamp(0, 127) as usize);
            }
        }
    }
    pub(super) fn tick(&mut self, line: &mut [i16], model: u32, frame: u32) -> i32 {
        if model == FIRST || model == FIRST + 1 {
            // The two string models run at 48 kHz and interpolate each pair.
            if frame & 1 != 0 {
                return self.previous;
            }
            let x = if model == FIRST {
                clip(
                    self.strings
                        .iter_mut()
                        .zip(line.as_chunks_mut::<1025>().0)
                        .map(|(p, dl)| p.tick(dl, &mut self.seed, self.probability, self.loss))
                        .sum(),
                )
            } else {
                self.bow(line, frame)
            };
            let out = (self.previous + x) >> 1;
            self.previous = x;
            return out;
        }
        if model == FIRST + 2 {
            self.reed(line)
        } else {
            self.flute(line, frame)
        }
    }
    // The bow and flute delay taps retain the original signed eight-bit precision.
    fn bow(&mut self, line: &mut [i16], frame: u32) -> i32 {
        let (bridge, neck) = line[..5120].split_at_mut(1024);
        let head = self.head as usize;
        let bridge_value = tap(bridge, head, self.delay_a) << 8;
        let nut = tap(neck, head, self.delay_b) << 8;
        self.low = (bridge_value * 14008 + self.low * 18022) >> 15;
        let i = self.envelope as usize;
        let bow = (unsigned(BOW, i >> 1) + unsigned(BOW, (i + 1) >> 1)) >> 1;
        let delta = bow + self.low + nut;
        let friction = ((delta * self.excitation) >> 5).abs().min(131071);
        let velocity = unsigned(FRICTION, (friction >> 9) as usize).wrapping_mul(delta) >> 15;
        neck[head & 4095] = i16::from(((-self.low + velocity) >> 8) as i8);
        bridge[head & 1023] = i16::from(((-nut + velocity) >> 8) as i8);
        self.head = (self.head + 1) & 4095;
        self.envelope += 1;
        if frame == 22 {
            self.envelope = self.envelope.min((752 - 32) * 2);
        }
        let temp = ((bridge_value * 6553) >> 15)
            + ((self.filter[0] * 6948) >> 12)
            + ((self.filter[1] * -2959) >> 12);
        let x = temp - self.filter[1];
        self.filter = [temp, self.filter[0]];
        clip(x)
    }
    fn reed(&mut self, line: &mut [i16]) -> i32 {
        let head = self.head as usize;
        let mut breath = (noise_sample(&mut self.seed) * self.excitation) >> 15;
        breath = ((breath * 26214) >> 15) + 26214;
        let wave = tap(&line[..2048], head, self.delay_a) >> 1;
        let pressure = ((-3891 * (wave + self.low)) >> 12) - breath;
        self.low = wave;
        let reed = clip(((pressure * -1229) >> 12) + 22938);
        let out = clip((pressure.wrapping_mul(reed) >> 15) + breath);
        line[head & 2047] = out as i16;
        self.head = (self.head + 1) & 2047;
        self.filter[0] =
            (self.coefficient * out + (4096 - self.coefficient) * self.filter[0]) >> 12;
        self.filter[0]
    }
    fn flute(&mut self, line: &mut [i16], frame: u32) -> i32 {
        let (jet, bore) = line[..5120].split_at_mut(1024);
        let head = self.head as usize;
        let bore_value = tap(bore, head, self.delay_a) << 9;
        let jet_value = tap(jet, head, self.delay_b) << 9;
        let pressure = unsigned(BLOW, self.envelope as usize) << 1;
        let random = (noise_sample(&mut self.seed) * self.excitation) >> 12;
        let breath = pressure + ((random * pressure) >> 15);
        self.low = (-self.coefficient * bore_value + (4096 - self.coefficient) * self.low) >> 12;
        self.filter[1] = ((4055 * self.filter[1]) >> 12) + self.low - self.filter[0];
        self.filter[0] = self.low;
        let reflected = self.filter[1] >> 1;
        jet[head & 1023] = i16::from(((breath - reflected) >> 9) as i8);
        let drive = word(JET, (jet_value.clamp(0, 65535) >> 8) as usize) + reflected;
        bore[head & 4095] = i16::from((drive >> 9) as i8);
        self.head = self.head.wrapping_add(1);
        if frame & 3 != 3 {
            self.envelope += 1;
        }
        if frame == 23 {
            self.envelope = self.envelope.min(392 - 32);
        }
        clip(bore_value >> 1)
    }
}
