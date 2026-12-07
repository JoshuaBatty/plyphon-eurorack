//! A fixed bank of factory grains with priority stealing and pre-emptive crossfades.
use super::{
    seed_clock::{uniform, Seed, SeedClock},
    Envelope, WaveSettings, WavetableGrain,
};
use bytemuck::{Pod, Zeroable};

pub(super) struct Settings {
    pub wave: WaveSettings,
    pub position: f32,
    pub duration: f32,
    pub shape: f32,
    pub scatter: f32,
    pub mode: u32,
    pub density: f32,
    pub sync: f32,
    pub mono: bool,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Voice {
    grain: WavetableGrain,
    envelope: Envelope,
    remaining: i32,
    fade: f32,
    decrement: f32,
}
impl Voice {
    fn fade_out(&mut self, duration: i32) {
        if self.remaining > duration {
            self.decrement = 1. / duration as f32;
            self.remaining = (self.fade * duration as f32) as i32;
        }
    }
    fn active(&self) -> bool {
        self.fade > 0. && self.grain.active()
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Allocator {
    voices: [Voice; 32],
    priority: [u8; 32],
    interval: i32,
    clock: SeedClock,
    rng: u32,
    previous_gate: u32,
    pending: u32,
}

impl Allocator {
    pub(super) fn init(&mut self) {
        self.priority = std::array::from_fn(|i| i as u8);
        self.interval = 1;
        self.rng = 0x21;
        self.clock.init();
    }

    pub(super) fn gate(&mut self, high: bool) {
        let gate = u32::from(high);
        self.pending |= gate & !self.previous_gate;
        self.previous_gate = gate;
    }

    fn start(&mut self, p: &Settings, seed: Seed) {
        let count = (1 + self.voices.iter().filter(|v| v.active()).count()) as f32;
        let spread = (p.scatter + 1. - seed.regularity).min(1.);
        let center = uniform(&mut self.rng) - 0.5;
        let pan = 0.5 + center * (0.5 * count * spread * uniform(&mut self.rng)).min(1.);

        // The three unmodulated shape, duration and pitch reads each take two draws.
        for _ in 0..6 {
            uniform(&mut self.rng);
        }
        if p.scatter == 0. {
            uniform(&mut self.rng);
        }
        let wave = p.position + (uniform(&mut self.rng) - p.position) * p.scatter;
        let envelope = Envelope::new(p.duration, p.shape, 48000.);
        self.voices[self.priority[0] as usize] = Voice {
            grain: p
                .wave
                .start(wave, pan, count.sqrt().recip(), &envelope, seed.fraction),
            envelope,
            remaining: p.duration as i32,
            fade: 1.,
            decrement: 0.,
        };
        let t = self.interval;
        self.interval = 0;
        if p.mono {
            self.priority.rotate_left(1);
            for (i, &slot) in self.priority[..31].iter().enumerate() {
                self.voices[slot as usize].fade_out(if i == 0 { t.min(240) } else { 240 });
            }
            return;
        }
        let fade = if t < 1200 {
            self.priority.rotate_left(1);
            if t > 240 {
                [240, 240, t + 1, 4800]
            } else {
                [t + 1, 240, 240, 4800]
            }
        } else {
            self.prioritize();
            [240, 240, t.min(4800), t.max(4800)]
        };
        for (&slot, time) in self.priority.iter().zip(fade) {
            self.voices[slot as usize].fade_out(time);
        }
    }

    // A four-entry max heap keeps the same ordering of tied voices as the
    // original partial sort. Ties affect which still-sounding grain fades next.
    fn prioritize(&mut self) {
        let left = |slot: u8| self.voices[usize::from(slot)].remaining;
        let q = &mut self.priority;
        let sift = |heap: &mut [u8], start: usize, value| {
            let mut hole = start;
            while 2 * hole + 1 < heap.len() {
                let mut child = 2 * hole + 1;
                if child + 1 < heap.len() && left(heap[child]) <= left(heap[child + 1]) {
                    child += 1;
                }
                heap[hole] = heap[child];
                hole = child;
            }
            while hole > start && left(heap[(hole - 1) / 2]) < left(value) {
                heap[hole] = heap[(hole - 1) / 2];
                hole = (hole - 1) / 2;
            }
            heap[hole] = value;
        };
        for i in [1, 0] {
            let value = q[i];
            sift(&mut q[..4], i, value);
        }
        for i in 4..q.len() {
            if left(q[i]) < left(q[0]) {
                let value = q[i];
                q[i] = q[0];
                sift(&mut q[..4], 0, value);
            }
        }
        for i in (1..4).rev() {
            let value = q[i];
            q[i] = q[0];
            sift(&mut q[..i], 0, value);
        }
    }

    pub(super) fn advance_drift(&mut self) {
        uniform(&mut self.rng);
    }

    pub(super) fn tick(&mut self, p: &Settings, frozen: bool) -> [f32; 2] {
        if let Some(seed) = self.clock.tick(
            p.mode,
            p.density,
            p.sync,
            self.previous_gate != 0,
            self.pending != 0,
            &mut self.rng,
        ) {
            if !frozen {
                self.start(p, seed);
            }
        }
        self.pending = 0;
        let mut out = [0.; 2];
        for v in &mut self.voices {
            if !v.active() {
                continue;
            }
            if !frozen {
                v.fade = (v.fade - v.decrement).max(0.);
                v.remaining -= 1;
            }
            v.grain.render(&v.envelope, frozen, v.fade, &mut out);
            if !v.active() {
                v.remaining = 0;
            }
        }
        self.interval = self.interval.saturating_add(1);
        out
    }
}
