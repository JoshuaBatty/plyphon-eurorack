//! Clocked pulse shaping, delayed repeats and probabilistic pulse trains.

use bytemuck::{Pod, Zeroable};
const DELAY: &[u8; 514] = include_bytes!("tables/pulse-delay.u16le");

pub(super) fn lookup(bytes: &[u8; 514], position: u32) -> u16 {
    let i = (position >> 8) as usize;
    let at = |n: usize| i32::from(u16::from_le_bytes([bytes[2 * n], bytes[2 * n + 1]]));
    let a = at(i);
    (a + (((at(i + 1) - a) * (position & 255) as i32) >> 8)) as u16
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Pulse {
    wait: u16,
    length: u16,
    delay: u16,
    repeats: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct PulseShaper {
    pulses: [Pulse; 32],
    previous: u16,
    retrigger: u16,
}

impl PulseShaper {
    pub(super) fn tick(&mut self, mut edge: bool, knobs: [u32; 4]) -> i32 {
        let [wait, length, delay, n] = knobs;
        let length = lookup(DELAY, length >> 1);
        let delay = lookup(DELAY, delay >> 1).wrapping_sub(1);
        let mut active = 0;
        for p in &mut self.pulses {
            if p.repeats == 0 {
                if edge {
                    p.repeats = (n >> 13) as u16 + 1;
                    p.wait = lookup(DELAY, wait);
                    p.length = length;
                    p.delay = delay;
                    edge = false;
                    active += u16::from(p.wait == 0);
                }
                continue;
            }
            if p.repeats > 1 {
                p.length = p.length.min(p.delay);
            }
            if p.wait > 0 {
                p.wait -= 1;
                continue;
            }
            if p.length > 0 {
                p.length -= 1;
                active += 1;
            }
            if p.delay > 0 {
                p.delay -= 1;
            } else {
                p.repeats -= 1;
                p.length = length;
                p.delay = delay;
            }
        }
        if self.previous > 0 && active > self.previous {
            self.retrigger = 6;
        }
        self.previous = active;
        self.retrigger = self.retrigger.saturating_sub(1);
        if active > 0 && self.retrigger == 0 {
            20480
        } else {
            0
        }
    }
}

pub(super) fn random(seed: &mut u32) -> u16 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 16) as u16
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Randomizer {
    delay: [u16; 32],
    pending: u16,
    retrigger: u16,
}

impl Randomizer {
    pub(super) fn reset(&mut self) {
        self.delay.fill(u16::MAX);
    }
    pub(super) fn tick(&mut self, edge: bool, knobs: [u32; 4], seed: &mut u32) -> i32 {
        let [accept, repeat, average, jitter] = knobs;
        let mut new_pulse = u32::from(random(seed)) <= accept && edge;
        self.pending = self.pending.wrapping_add(u16::from(new_pulse));
        for delay in &mut self.delay {
            if *delay == u16::MAX {
                if !new_pulse {
                    continue;
                }
                new_pulse = false;
            } else if *delay != 0 {
                *delay -= 1;
                continue;
            } else if u32::from(random(seed)) < repeat {
                self.pending = self.pending.wrapping_add(1);
            } else {
                *delay = u16::MAX;
                continue;
            }
            let variation = (i32::from(random(seed) as i16) * jitter as i32) >> 16;
            let time = ((average & !1) as i32 + variation).clamp(0, 65535);
            *delay = lookup(DELAY, time as u32);
        }
        if self.retrigger > 0 {
            self.retrigger -= 1;
        } else if self.pending > 0 {
            self.retrigger = 12;
            self.pending -= 1;
        }
        if self.retrigger > 6 {
            20480
        } else {
            0
        }
    }
}
