//! Peaks' six-square-wave hi-hat and feedback FM drum.

use super::{interpolate, pulse, BandPass, DrumClock, CUTOFF, DAMP};
use crate::dsp::{oscillator_increment_48k, wave_1024};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const SINE: &[u8; 2050] = include_bytes!("tables/sine.i16le");
const DRIVE: &[u8; 2050] = include_bytes!("tables/overdrive.i16le");
const EXPO: &[u8; 514] = include_bytes!("tables/expo.u16le");
const DECAY: &[u8; 1028] = include_bytes!("tables/env-increments.u32le");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Hat {
    phase: [u32; 6],
    filter: [BandPass; 2],
    envelope: u32,
}

impl Hat {
    fn tick(&mut self, trigger: bool, cutoff: [i32; 2], damp: [i32; 2]) -> i32 {
        let mut metal = 0;
        for (p, inc) in self
            .phase
            .iter_mut()
            .zip([48318382, 71582788, 37044092, 54313440, 66214079, 93952409])
        {
            *p = p.wrapping_add(inc);
            metal += (*p >> 31) as i32 * 4096;
        }
        let mut band = || self.filter[0].step(metal, cutoff[0], damp[0], -32767);
        let noise = (band() + band()).clamp(0, 32767);
        let level = pulse(&mut self.envelope, 4093, u32::from(trigger) * 491520) >> 4;
        let input = (level.wrapping_mul(noise) >> 14).clamp(-32767, 32767);
        let mut high = || self.filter[1].outputs(input, cutoff[1], damp[1], -32767).1;
        ((high() + high()) * 2).clamp(-32767, 32767)
    }
}

struct Settings {
    pitch: i32,
    sweep: u32,
    aux: u32,
    decay: [u32; 2],
    noise: i32,
    drive: i32,
}

fn decay_increment(v: u32) -> u32 {
    let i = (v >> 8) as usize;
    let at = |n: usize| u32::from_le_bytes(DECAY[n * 4..][..4].try_into().unwrap());
    let a = at(i);
    a - ((a - at(i + 1)).wrapping_mul(v & 255) >> 8)
}

impl Settings {
    fn new([freq, amount, decay, color]: [u32; 4]) -> Self {
        let n = color.saturating_sub(32768);
        let d = 32767u32.saturating_sub(color);
        Self {
            pitch: 3072 + ((9216 * freq) >> 16) as i32,
            sweep: ((amount >> 2) * 3) >> 2,
            aux: 2048u32.saturating_sub(freq >> 4).min(1024),
            decay: [
                decay_increment(16384 + (decay >> 1)),
                decay_increment(8192 + (decay >> 2)),
            ],
            noise: ((((n * n) >> 15) >> 2) * 5) as i32,
            drive: ((d * d) >> 14) as i32,
        }
    }
}

fn envelope(phase: u32) -> u32 {
    let index = (phase >> 24) as usize;
    let at = |i: usize| u32::from(u16::from_le_bytes([EXPO[2 * i], EXPO[2 * i + 1]]));
    let a = at(index);
    65535 - (a + (((at(index + 1) - a) * ((phase >> 8) & 65535)) >> 16))
}

fn mix(a: i32, b: i32, balance: i32) -> i32 {
    (a * (65535 - balance) + b * balance) >> 16
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Fm {
    phase: u32,
    increment: u32,
    amp: u32,
    sweep: u32,
    aux: u32,
    rng: u32,
    tick: u32,
}

impl Fm {
    fn next(&mut self, p: &Settings, trigger: bool, previous: i32) -> i32 {
        if trigger {
            self.amp = 0;
            self.sweep = 0;
            self.aux = 0;
            self.phase = (0x3fff * p.sweep) >> 16;
        }
        self.sweep = self.sweep.saturating_add(p.decay[1]);
        self.aux = self.aux.saturating_add(4473924);
        self.tick = (self.tick + 1) & 3;
        if self.tick == 0 {
            let sweep = ((envelope(self.sweep) * p.sweep) >> 16) as i32;
            let attack = ((envelope(self.aux) * p.aux) >> 15) as i32;
            self.increment = oscillator_increment_48k(p.pitch + sweep + attack + (previous >> 6));
        }
        self.phase = self.phase.wrapping_add(self.increment);
        let mut signal = wave_1024(SINE, self.phase);
        if p.noise > 0 {
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            signal = mix(signal, i32::from((self.rng >> 16) as i16), p.noise);
        }
        self.amp = self.amp.saturating_add(p.decay[0]);
        signal = (signal * envelope(self.amp) as i32) >> 16;
        if p.drive > 0 {
            let phase = ((signal as u32) << 16).wrapping_add(1 << 31);
            signal = mix(signal, wave_1024(DRIVE, phase), p.drive);
        }
        signal
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Drums {
    clock: DrumClock,
    hat: Hat,
    fm: Fm,
    model: u64,
}

impl Unit for Drums {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let mode = ctx.ins.control(5).round() as u64;
        if mode != self.model {
            self.hat = Hat::zeroed();
            self.fm = Fm {
                amp: u32::MAX,
                sweep: u32::MAX,
                rng: ctx.ins.control(6) as u32,
                ..Fm::zeroed()
            };
            self.clock.output = 0;
            self.model = mode;
        }
        match mode {
            6 => {
                let cutoff = [105 << 7, 110 << 7].map(|v| interpolate(CUTOFF, v));
                let damp = [24000, 0].map(|v| interpolate(DAMP, v));
                self.clock
                    .render(ctx, |edge, _| self.hat.tick(edge, cutoff, damp));
            }
            7 => {
                let p = Settings::new(super::words(ctx));
                self.clock
                    .render(ctx, |edge, prev| self.fm.next(&p, edge, prev));
            }
            _ => self.clock.stop(ctx),
        }
        DoneAction::Nothing
    }
}
