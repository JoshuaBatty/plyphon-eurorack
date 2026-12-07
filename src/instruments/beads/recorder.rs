//! Beads' four recording media, filtered feedback loop and stereo output stages.
use super::{
    delay::{Delay, Tap},
    record_grains::Grains,
    reverb::Reverb,
    seed_clock::{Seed, SeedClock},
    synth::limit,
    wow::Wow,
};
use crate::dsp::{
    filter::{fast_tangent, Filter},
    held_sample_width, hermite, mulaw_pcm,
};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

pub(super) type Frame = [f32; 2];
const N: usize = 12;
const ROOM: usize = 32768;
const WORDS: usize = 768000;

pub(super) struct Parameters {
    pub time: f32,
    pub size: f32,
    pub pitch: f32,
    pub shape: f32,
    pub scatter: f32,
    pub reverse: bool,
    pub freeze: bool,
    pub monophonic: bool,
    pub density: f32,
    pub free_delay: bool,
    bandwidth: f32,
    mode: u32,
    sync: f32,
    feedback: f32,
    reverb: f32,
    mix: f32,
}

pub(super) struct Media {
    pub quality: u32,
    pub mono: bool,
    pub frames: usize,
    pub rate: f32,
    pub output_rate: f32,
}
impl Media {
    fn new(quality: u32, mono: bool) -> Self {
        let (frames, rate, output_rate) = match quality {
            1 => (192000, 48000., 48000.),
            2 => (256000, 32000., 32000.),
            3 => (256000, 24000., 48000.),
            _ => (384000, 24000., 24000.),
        };
        Self {
            quality,
            mono,
            frames: frames * if mono { 2 } else { 1 },
            rate,
            output_rate,
        }
    }
    fn pcm(&self, x: f32) -> i16 {
        let v = (x * 32768.) as i16;
        match self.quality {
            1 => v,
            4 => (mulaw_pcm(v) * 32768.) as i16,
            _ => v & !15,
        }
    }
    fn value(&self, pcm: i16) -> f32 {
        let v = f32::from(pcm) / 32768.;
        if self.quality == 4 {
            (v * 100000.).round() / 100000.
        } else {
            v
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Line {
    head: u32,
    written: u32,
    tail: [Frame; 256],
    tail_count: u32,
    tail_length: u32,
    frozen: u32,
}
impl Line {
    fn write(&mut self, m: &Media, memory: &mut [i16], mut pair: Frame, freeze: bool) {
        if freeze {
            if self.frozen == 0 {
                self.tail_count = 0;
            }
            if self.tail_count < 256 {
                self.tail[self.tail_count as usize] = pair;
                self.tail_count += 1;
            }
        } else {
            if self.frozen != 0 {
                self.tail_length = self.tail_count;
            }
            if self.tail_count > 0 {
                let t = self.tail_count as f32 / self.tail_length as f32;
                let gain = t * t * (3. - 2. * t);
                for (x, y) in pair
                    .iter_mut()
                    .zip(self.tail[(self.tail_length - self.tail_count) as usize])
                {
                    *x += (y - *x) * gain;
                }
                self.tail_count -= 1;
            }
            let index = self.head as usize;
            if m.mono {
                memory[index] = m.pcm((pair[0] + pair[1]) * 0.5);
            } else {
                let [l, r] = pair.map(|x| m.pcm(x));
                memory[2 * index] = l;
                memory[2 * index + 1] = r;
            }
            self.head = if self.head == 0 {
                m.frames as u32 - 1
            } else {
                self.head - 1
            };
            self.written = (self.written + 1).min(m.frames as u32);
        }
        self.frozen = u32::from(freeze);
    }
    fn read(&self, m: &Media, memory: &[i16], delay: i32) -> Frame {
        let first = (self.head as usize + (delay >> 10) as usize + m.frames - 1) % m.frames;
        let frac = (delay & 1023) as f32 / 1024.;
        let samples: [Frame; 4] = std::array::from_fn(|j| {
            let i = (first + j) % m.frames;
            if self.written == 0
                || (self.written < m.frames as u32 && i != 0 && i <= self.head as usize)
            {
                [0.; 2]
            } else if m.mono {
                [m.value(memory[i]); 2]
            } else {
                [m.value(memory[i * 2]), m.value(memory[i * 2 + 1])]
            }
        });
        std::array::from_fn(|ch| hermite(samples.map(|x| x[ch]), frac))
    }
}

#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const UP:[f32;24]=[
    -4.287457573e-04,-8.226487157e-04,7.100052364e-04,2.247177610e-03,
    4.027580292e-04,-4.271779932e-03,-3.893072135e-03,4.843915649e-03,
    1.019934854e-02,-9.694387912e-04,-1.727659358e-02,-1.027548927e-02,
    2.001194882e-02,2.929003471e-02,-1.083867877e-02,-5.164495731e-02,
    -1.821391107e-02,6.671043028e-02,7.404344683e-02,-5.604828388e-02,
    -1.683376729e-01,-2.385313356e-02,3.910061488e-01,7.674091912e-01
];
fn fir(h: &[Frame], phase: usize, stride: usize) -> Frame {
    let mut pair = [0.; 2];
    for (j, k) in (phase..48).step_by(stride).enumerate().rev() {
        let coeff = UP[k.min(47 - k)] * if stride == 1 { 0.5 } else { 1. };
        for (sum, x) in pair.iter_mut().zip(h[j]) {
            *sum += coeff * x;
        }
    }
    pair
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Engine {
    grains: Grains,
    delay: Delay,
    transition: f32,
    line: Line,
    seed: SeedClock,
    rng: u32,
    auto_phase: f32,
    down: [Frame; 48],
    up: [Frame; 24],
    feedback: f32,
    old: Frame,
    filters: [Filter; 2],
    peak: [[f32; 2]; 3],
    room: Reverb,
    wow: Wow,
    levels: [f32; 6],
}

impl Engine {
    fn init(&mut self, m: &Media) {
        bytemuck::bytes_of_mut(self).fill(0);
        self.grains.init();
        self.delay.init(m.output_rate);
        self.transition = -1.5;
        self.seed.init(m.output_rate);
        self.rng = 0x21;
        self.peak = [[0.5; 2]; 3];
        self.room.init(m.output_rate);
        for filter in &mut self.filters {
            filter.configure(fast_tangent(40. / m.rate), 0.5);
        }
    }
    fn block(
        &mut self,
        m: &Media,
        p: &Parameters,
        mem: &mut [i16],
        input: &[Frame; N],
        gate: &[[u32; 2]; N],
        out: &mut [Frame; N],
    ) {
        let mut triggers: [Option<Seed>; N] = std::array::from_fn(|_| None);
        let delay_mode = self.transition > 0.;
        let threshold = if delay_mode { 0.98 } else { 0.99 };
        let direction = if p.size > threshold { 1. } else { -1. };
        self.transition = (self.transition + direction * N as f32 / m.output_rate).clamp(-1.5, 1.5);
        let wet_fade = (self.transition.abs() / 0.75).min(1.);
        let wet_fade = wet_fade * wet_fade * (3. - 2. * wet_fade);
        let taps = if delay_mode {
            self.delay.controls(m, p, gate, &mut self.rng)
        } else {
            for (seed, [high, rising]) in triggers.iter_mut().zip(gate) {
                *seed = if p.mode == 0 {
                    let due = self.auto_phase <= 0. && p.density > 0.;
                    if due {
                        self.auto_phase += m.output_rate / p.density;
                    }
                    self.auto_phase = (self.auto_phase - 1.).max(-1.);
                    (due || *rising != 0).then_some(Seed {
                        fraction: 0.,
                        regularity: 1.,
                    })
                } else {
                    self.seed.tick(
                        p.mode,
                        p.density,
                        p.sync,
                        *high != 0,
                        *rising != 0,
                        &mut self.rng,
                    )
                };
            }
            [[Tap::zeroed(); 8]; N]
        };
        let (room, memory) = mem.split_at_mut(ROOM);
        let ratio = if m.quality == 3 { 2 } else { 1 };
        let count = N / ratio;
        let steps = self.delay.steps(p.pitch, p.bandwidth, count);
        let max_gain = if delay_mode { 1.5 } else { 3. };
        let feedback_step = (p.feedback - self.feedback) / count as f32;
        let distortion = match m.quality {
            1 => 0.,
            4 => 1.75,
            _ => 1.3,
        };
        let lp = match m.quality {
            1 => 0.999,
            4 => 0.75,
            _ => 0.9,
        };
        let mut wet = [[0.; 2]; N];
        for j in 0..count {
            let clean = if ratio == 1 {
                input[j]
            } else {
                self.down.rotate_right(2);
                self.down[0] = input[2 * j + 1];
                self.down[1] = input[2 * j];
                fir(&self.down, 0, 1)
            };
            self.feedback += feedback_step;
            let gain = if distortion > 0. {
                self.feedback * (max_gain / distortion)
            } else {
                self.feedback * self.feedback * max_gain
            };
            let x = std::array::from_fn(|ch| clean[ch] + self.old[ch] * gain);
            let mut x = limit(x, &mut self.peak[0], 1. / m.rate, 0.95);
            if distortion > 0. {
                for ch in 0..2 {
                    let v = (x[ch] * distortion).clamp(-3., 3.);
                    let soft = v * (27. + v * v) / (27. + 9. * v * v);
                    x[ch] = clean[ch] + self.feedback * (soft - clean[ch]);
                }
            }
            let mut seed = None;
            let regularity = triggers[j * ratio].as_ref().map(|s| s.regularity);
            for k in 0..ratio {
                if let Some(mut s) = triggers[j * ratio + k].take() {
                    if seed.is_none() {
                        s.fraction = (s.fraction + k as f32) / ratio as f32;
                        s.regularity = regularity.unwrap_or(s.regularity);
                        seed = Some(s);
                    }
                }
            }
            self.line.write(m, memory, x, p.freeze);
            let read = |d| self.line.read(m, memory, d);
            let frame = if delay_mode {
                self.delay
                    .audio(&taps[j * ratio], ratio as i32, steps, read)
            } else {
                self.grains.tick(m, p, seed, &mut self.rng, read)
            };
            for (ch, x) in frame.into_iter().enumerate() {
                self.old[ch] += lp * (self.filters[ch].multimode(x).0 - self.old[ch]);
            }
            if ratio == 1 {
                wet[j] = frame;
            } else {
                self.up.rotate_right(1);
                self.up[0] = frame;
                wet[2 * j] = fir(&self.up, 0, 2);
                wet[2 * j + 1] = fir(&self.up, 1, 2);
            }
        }
        let reverb = p.reverb * p.reverb * 0.9;
        let decay = p.reverb * p.reverb * p.reverb;
        let time = if m.quality == 1 {
            0.3 + 0.6 * decay
        } else {
            0.45 + 0.5 * decay
        };
        let send = reverb * (2. - reverb);
        let gain = 0.2 * (1. - 0.333 * time);
        let target = [
            0.,
            (1. - p.mix) * (1. + p.mix) * 0.75,
            p.mix * (2. - p.mix) * 1.5 * wet_fade,
            (1. - reverb) * (1. + reverb),
            0.4 / gain,
            send * (2. - send) * gain,
        ];
        let steps: [f32; 6] = std::array::from_fn(|k| (target[k] - self.levels[k]) / N as f32);
        if m.quality == 4 {
            self.wow.configure(m.output_rate, &mut self.rng);
        }
        for ((out, input), wet) in out.iter_mut().zip(input).zip(wet) {
            for (v, s) in self.levels.iter_mut().zip(steps) {
                *v += s;
            }
            let dry = input.map(|x| match m.quality {
                2 => (x * 4096.).trunc() / 4096.,
                4 => m.value(m.pcm(x)),
                _ => x,
            });
            let mut frame =
                std::array::from_fn(|ch| self.levels[1] * dry[ch] + self.levels[2] * wet[ch]);
            if m.quality == 4 {
                frame = self.wow.tick(frame);
            }
            frame = limit(frame, &mut self.peak[1], 1. / (m.output_rate * 4.), 0.9);
            frame = self.room.tick(
                room,
                frame,
                &self.levels,
                time,
                if m.quality == 1 { 0.6 } else { 0.4 },
            );
            *out = limit(frame, &mut self.peak[2], 1. / (m.output_rate * 6.), 0.9);
        }
    }
}

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if !matches!(ctx.input_rates.len(), 19 | 21) || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Recorder::zeroed(),
            size_of::<Engine>() + (ROOM + WORDS) * 2,
            align_of::<Engine>(),
        ))
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Recorder {
    remaining: f64,
    input: [Frame; N],
    out: [Frame; N],
    gate: [[u32; 2]; N],
    held: Frame,
    cursor: u32,
    setting: u32,
    high: u32,
    pending: u32,
}
impl Unit for Recorder {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let val = |i, min, max| {
            let x = ctx.ins.control(i);
            if x.is_finite() {
                x.clamp(min, max)
            } else {
                0.
            }
        };
        let quality = val(3, 0., 4.).round() as u32;
        let Some((left, right)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        if quality == 0 {
            left.fill(0.);
            right.fill(0.);
            self.setting = 0;
            return DoneAction::Nothing;
        }
        let m = Media::new(quality, val(4, 0., 1.) >= 0.5);
        let (words, mem) = ctx
            .aux
            .cast_mut::<i16>()
            .split_at_mut(size_of::<Engine>() / 2);
        let state: &mut Engine = bytemuck::from_bytes_mut(bytemuck::cast_slice_mut(words));
        let setting = quality + 4 * u32::from(m.mono);
        if setting != self.setting {
            *self = Self::zeroed();
            self.setting = setting;
            state.init(&m);
            mem[..ROOM].fill(0);
        }
        let p = Parameters {
            freeze: val(5, 0., 1.) >= 0.5,
            time: val(6, 0., 1.),
            size: val(7, 0., 1.),
            density: val(8, 0., 80.),
            free_delay: ctx.ins.len() >= 21 && val(19, 0., 1.) >= 0.5,
            bandwidth: if ctx.ins.len() >= 21 {
                val(20, 0., 1.)
            } else {
                0.5
            },
            pitch: val(9, -36., 36.),
            shape: val(10, 0., 1.),
            scatter: val(11, 0., 1.),
            reverse: val(12, 0., 1.) >= 0.5,
            feedback: val(13, 0., 1.),
            reverb: val(14, 0., 1.),
            mix: val(15, 0., 1.),
            mode: val(16, 0., 4.).round() as u32,
            sync: val(17, 0., 1.),
            monophonic: val(18, 0., 1.) >= 0.5,
        };
        for (i, (l, r)) in left.iter_mut().zip(right).enumerate() {
            let at = |ch| {
                ctx.ins
                    .audio(ch)
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| ctx.ins.control(ch))
            };
            let high = u32::from(at(2) > 0.);
            self.pending |= u32::from(high > self.high);
            self.high = high;
            let mut time = f64::from(m.output_rate);
            let mut sum = [0_f64; 2];
            while time > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut time);
                if tick {
                    let j = self.cursor as usize;
                    self.input[j] =
                        [at(0), at(1)].map(|x| if x.is_finite() { x.clamp(-4., 4.) } else { 0. });
                    self.gate[j] = [self.high, self.pending];
                    self.pending = 0;
                    self.held = self.out[j];
                    self.cursor = (self.cursor + 1) % N as u32;
                    if self.cursor == 0 {
                        state.block(&m, &p, mem, &self.input, &self.gate, &mut self.out);
                    }
                }
                for (s, x) in sum.iter_mut().zip(self.held) {
                    *s += f64::from(x) * width;
                }
            }
            [*l, *r] = sum.map(|v| (v / f64::from(m.output_rate)) as f32);
        }
        DoneAction::Nothing
    }
}
