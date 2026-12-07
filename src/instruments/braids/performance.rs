//! Braids' 4 kHz performance controls and its 96 kHz output stage.

use super::{digital, scales::SCALES, waveline::crossfade, Wavetable, BANKS, MAP};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::ProcessCtx;

const BLOCK: u32 = 24;
const RATE: f64 = 96000.;
const SIGNATURE_SEED: u32 = 0x21c4;

#[derive(Copy, Clone)]
pub(super) struct Settings {
    attack: usize,
    decay: usize,
    vca: bool,
    modulation: [i32; 3],
    drift: i32,
    scale: usize,
    root: i32,
    signature: i32,
    seed: u32,
    factor: u32,
    mask: i32,
}
impl Settings {
    pub(super) fn read(ctx: &ProcessCtx<'_>, engaged: bool) -> Option<Self> {
        if ctx.ins.len() != 19 {
            return None;
        }
        let option = |i, last| ctx.ins.control(i).round().clamp(0., last as f32) as usize;
        let vca = option(8, 1) != 0;
        let modulation = [9, 10, 11].map(|i| option(i, 15) as i32);
        let drift = option(12, 4) as i32;
        let scale = option(13, 48);
        let signature = option(15, 4) as i32;
        let factor = [24, 12, 6, 4, 3, 2, 1][option(17, 6)];
        let mask = [0xc000, 0xe000, 0xf000, 0xf800, 0xff00, 0xfff0, 0xffff][option(18, 6)];
        if !engaged
            && !vca
            && modulation == [0; 3]
            && drift == 0
            && scale == 0
            && signature == 0
            && factor == 1
            && mask == 0xffff
        {
            return None;
        }
        let serial = ctx.ins.control(16);
        Some(Self {
            attack: option(6, 15) * 8,
            decay: option(7, 15) * 8,
            vca,
            modulation,
            drift,
            scale,
            root: (60 + option(14, 11) as i32) * 128,
            signature: signature * signature * 4095,
            seed: if serial.is_finite() {
                option(16, 16383) as u32
            } else {
                SIGNATURE_SEED
            },
            factor,
            mask,
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Envelope {
    phase: u32,
    segment: u32,
    start: u32,
    end: u32,
    value: u32,
}
impl Envelope {
    fn trigger(&mut self, segment: u32) {
        if segment == 2 {
            self.value = 0;
        }
        self.start = self.value;
        self.end = if segment == 0 { 65535 } else { 0 };
        self.segment = segment;
        self.phase = 0;
    }
    fn render(&mut self, attack: usize, decay: usize) -> i32 {
        const RATES: &[u8] = include_bytes!("tables/envelope-rates.u32le");
        let rate = |segment| {
            let index = match segment {
                0 => attack,
                1 => decay,
                _ => return 0,
            };
            u32::from_le_bytes(RATES[4 * index..4 * index + 4].try_into().unwrap())
        };
        let increment = rate(self.segment);
        let (phase, end) = self.phase.overflowing_add(increment);
        self.phase = phase;
        let mix = |a: u32, b: u32, balance: u32| (a * (65535 - balance) + b * balance) >> 16;
        if end {
            self.value = mix(self.start, self.end, 65535);
            self.trigger(self.segment + 1);
        }
        if rate(self.segment) != 0 {
            let curve = digital::unsigned_wave(include_bytes!("tables/envelope.u16le"), self.phase);
            self.value = mix(self.start, self.end, curve as u32);
        }
        self.value as i32
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quantizer {
    book: [i16; 128],
    scale: u32,
    word: i32,
    low: i32,
    high: i32,
}
impl Quantizer {
    fn pitch(&mut self, pitch: i32, p: Settings) -> i32 {
        if p.scale == 0 {
            self.scale = 0;
            return pitch;
        }
        if self.scale != p.scale as u32 {
            self.scale = p.scale as u32;
            let notes = SCALES[p.scale];
            for i in 0..64 {
                let oct = (i / notes.len()) as i32 * 1536;
                self.book[64 + i] =
                    (oct + i32::from(notes[i % notes.len()])).clamp(-32767, 32767) as i16;
                self.book[63 - i] =
                    (i32::from(notes[notes.len() - 1 - i % notes.len()]) - oct - 1536)
                        .clamp(-32767, 32767) as i16;
            }
        }
        let x = pitch - p.root;
        if !(self.low..=self.high).contains(&x) {
            let upper = 3 + self.book[3..126].partition_point(|&v| i32::from(v) <= x);
            let at = |i: usize| i32::from(self.book[i]);
            let k = (upper - 2..=upper)
                .min_by_key(|&i| (x - at(i)).abs())
                .unwrap();
            self.word = at(k);
            self.low = (9 * at(k - 1) + 7 * self.word) >> 4;
            self.high = (9 * at(k + 1) + 7 * self.word) >> 4;
        }
        self.word + p.root
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Jitter {
    rng: u32,
    phase: u32,
    step: u32,
    external: i32,
    room: i32,
}
impl Jitter {
    fn tick(&mut self, intensity: i32) -> i32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        if self.rng as u16 == 0 {
            self.step = self.step.wrapping_mul(1664525).wrapping_add(1013904223);
            self.phase = self.phase.wrapping_add((self.step >> 16).pow(2));
            self.external = digital::word(digital::SINE, (self.phase >> 24) as usize) << 8;
        }
        self.room += (self.external - self.room) >> 16;
        (self.room * intensity) >> 19
    }
}

fn mix(a: i32, b: i32, balance: i32) -> i32 {
    (a * (65535 - balance) + b * balance) >> 16
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Signature {
    table: [i32; 257],
    seed: u32,
}
impl Signature {
    fn configure(&mut self, seed: u32) {
        if self.seed == seed + 1 {
            return;
        }
        self.seed = seed + 1;
        let skew = (seed as i32 & 15) << 11;
        let strength = ((seed >> 4) & 31) as i32;
        let frequency = 3 + ((seed >> 9) & 3) as usize;
        let width = ((((seed >> 11) & 7) as i32 + 1) << 7).pow(2);
        for i in 0..256 {
            let j = i as i32;
            let x = mix((j - 128) << 8, j * j - 32768, skew);
            let sigmoid = x * (8192 + (strength << 10)) / (8192 + ((strength * x.abs()) >> 5));
            let bump = digital::word(digital::SINE, (i * frequency) & 255);
            let gain = (x * x / width + 16) as u16;
            self.table[i] = mix(sigmoid, bump, 32768 * 128 / (128 + i32::from(gain)));
        }
        self.table[256] = self.table[255];
    }
    fn transform(&self, x: i32) -> i32 {
        let phase = (x + 32768) as usize;
        let a = self.table[phase >> 8];
        a + (((self.table[(phase >> 8) + 1] - a) * (phase & 255) as i32) >> 8)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Scan {
    waves: [u8; 4],
    x: i32,
    y: i32,
    previous: i32,
    increment: u32,
}
impl Scan {
    fn update(&mut self, model: u32, (pitch, timbre, color): (i32, i32, i32)) {
        self.increment = digital::increment(pitch, RATE) >> 1;
        if model == 0 {
            if (color - self.previous).abs() > 64 {
                self.previous = color;
            }
            let bank = 18 * ((self.previous * 20) >> 15) as usize;
            let location = (timbre * 2) * i32::from(BANKS[bank]);
            let i = bank + 1 + (location >> 16) as usize;
            self.waves = [BANKS[i], BANKS[i + 1], 0, 0];
            self.x = i32::from(location as u16);
        } else {
            let [x, y] = [timbre, color].map(|v| (v * 15) >> 4);
            let i = ((x >> 11) * 16 + (y >> 11)) as usize;
            self.waves = [MAP[i], MAP[i + 1], MAP[i + 16], MAP[i + 17]];
            [self.x, self.y] = [x, y].map(|v| i32::from((v << 5) as u16));
        }
    }
    fn tick(&self, phase: &mut u32, model: u32, sync: bool) -> i32 {
        let [a, b, c, d] = self.waves;
        let mut sum = 0;
        for i in 0..2 {
            *phase = phase.wrapping_add(self.increment);
            if sync && i == 0 {
                *phase = 0;
            }
            let p = *phase >> 1;
            let s = if model == 0 {
                crossfade(a, b, p, self.x)
            } else {
                mix(
                    crossfade(a, b, p, self.y),
                    crossfade(c, d, p, self.y),
                    self.x,
                )
            };
            sum += s >> 1;
        }
        sum
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Performance {
    remaining: f64,
    envelope: Envelope,
    quantizer: Quantizer,
    jitter: Jitter,
    signature: Signature,
    scan: Scan,
    digital: digital::Settings,
    frame: u32,
    pending_sync: u32,
    pending_strike: u32,
    strike_high: u32,
    gain: i32,
    target: i32,
    held: i32,
    output: i32,
    knobs: [i32; 3],
    active: u32,
}

impl Wavetable {
    pub(super) fn render_performance(&mut self, ctx: &mut ProcessCtx<'_>, p: Settings, model: u32) {
        let base = digital::controls(ctx);
        let state = &mut self.performance;
        if state.active == 0 {
            state.active = 1;
            state.frame = 0;
            state.remaining = 0.;
        }
        state.signature.configure(p.seed);
        let sync = ctx.ins.audio(4);
        let sync_dc = ctx.ins.control(4);
        let strike = ctx.ins.audio(5);
        let strike_dc = ctx.ins.control(5);
        let rate = ctx.audio.sample_rate.max(1.);
        let line = ctx.aux.cast_mut::<i16>();
        let output = ctx.outs.audio(0);
        let frames = output.len();
        let gate = |i: usize| sync.get(i).copied().unwrap_or(sync_dc);
        let use_sync = !p.vca && p.modulation == [0; 3];
        for (i, out) in output.iter_mut().enumerate() {
            let g = gate(i);
            state.pending_sync |= u32::from(g > 0. && self.gate <= 0.);
            self.gate = g;
            let high = u32::from(strike.get(i).copied().unwrap_or(strike_dc) > 0.);
            state.pending_strike |= u32::from(high > state.strike_high);
            state.strike_high = high;
            let mut left = RATE;
            let mut sum = 0.;
            while left > 0. {
                let offset = RATE - left;
                let (tick, width) =
                    crate::dsp::held_sample_width(&mut state.remaining, rate, &mut left);
                if tick {
                    let hit = state.frame == 0 && state.pending_strike != 0;
                    if state.frame == 0 {
                        let value = state.envelope.render(p.attack, p.decay);
                        let [fm, timbre, color] = p.modulation;
                        let pitch = state.quantizer.pitch(base.0, p)
                            + state.jitter.tick(p.drift)
                            + ((value * fm) >> 7);
                        let mut pitch = pitch.clamp(0, 16383);
                        if model < 7 && state.knobs[0] > 90 * 128 && pitch > 90 * 128 {
                            pitch = (state.knobs[0] + pitch) >> 1;
                        }
                        state.knobs = [
                            pitch,
                            (base.1 + ((value * timbre) >> 5)).clamp(0, 32767),
                            (base.2 + ((value * color) >> 5)).clamp(0, 32767),
                        ];
                        state.target = if p.vca { value } else { 65535 };
                        if hit {
                            state.envelope.trigger(0);
                        }
                        state.pending_strike = 0;
                        let [pitch, timbre, color] = state.knobs;
                        match model {
                            0..=1 => state.scan.update(model, (pitch, timbre, color)),
                            2..=6 => {
                                state.digital = digital::Settings::new(pitch, timbre, color, RATE)
                            }
                            _ => {}
                        }
                    }
                    let sync = state.pending_sync != 0 && use_sync;
                    state.pending_sync = 0;
                    let knobs = state.knobs.into();
                    let raw = match model {
                        0..=1 => state.scan.tick(&mut self.phase, model, sync),
                        2..=6 => self.digital.tick(model, sync, state.digital),
                        7 => self.harmonics.native(knobs, sync, || {
                            if use_sync {
                                super::harmonics::following_edge(i, frames, offset, rate, gate)
                            } else {
                                Some(false)
                            }
                        }),
                        _ => self
                            .synthesis
                            .native(model, state.frame, knobs, sync, hit, line),
                    };
                    if state.frame.is_multiple_of(p.factor) {
                        state.held = i32::from((raw & p.mask) as i16);
                    }
                    let sample = (state.held * state.gain) >> 16;
                    state.gain += (state.target - state.gain) >> 4;
                    state.output = mix(sample, state.signature.transform(sample), p.signature);
                    state.frame = (state.frame + 1) % BLOCK;
                }
                sum += width * f64::from(state.output);
            }
            *out = (sum / (RATE * 32768.)) as f32;
        }
    }
}

impl Performance {
    pub(super) fn init(&mut self) {
        self.jitter.rng = 0x21;
        self.envelope.segment = 2;
    }
    pub(super) fn engaged(&self) -> bool {
        self.active != 0
    }

    pub(super) fn restart_block(&mut self) {
        self.frame = 0;
        self.remaining = 0.;
    }

    // A later patch edit can assign an envelope which a previous strike started.
    pub(super) fn observe(&mut self, ctx: &ProcessCtx<'_>, frames: usize) {
        if ctx.ins.len() != 19 {
            return;
        }
        let rate = ctx.audio.sample_rate.max(1.);
        let (attack, decay) = (ctx.ins.control(6), ctx.ins.control(7));
        let index = |v: f32| v.round().clamp(0., 15.) as usize * 8;
        let gates = ctx.ins.audio(5);
        let scalar = ctx.ins.control(5);
        for i in 0..frames {
            let high = u32::from(gates.get(i).copied().unwrap_or(scalar) > 0.);
            self.pending_strike |= u32::from(high > self.strike_high);
            self.strike_high = high;
            let mut left = RATE;
            while left > 0. {
                let (tick, _) = crate::dsp::held_sample_width(&mut self.remaining, rate, &mut left);
                if tick {
                    if self.frame == 0 {
                        self.envelope.render(index(attack), index(decay));
                        if self.pending_strike != 0 {
                            self.envelope.trigger(0);
                        }
                        self.pending_strike = 0;
                        self.jitter.tick(0);
                    }
                    self.frame = (self.frame + 1) % BLOCK;
                    self.gain += (65535 - self.gain) >> 4;
                }
            }
        }
    }
}
