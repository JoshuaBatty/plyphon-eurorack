//! The Peaks bass drum excites a resonant filter with two pulses.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const CUTOFF: &[u8; 514] = include_bytes!("tables/svf-cutoff.u16le");
const DAMP: &[u8; 514] = include_bytes!("tables/svf-damp.u16le");
const DRUM_RATE: f64 = 48_000.;

fn interpolate(table: &[u8; 514], position: i32) -> i32 {
    let index = (position >> 7) as usize * 2;
    let read = |i| i32::from(u16::from_le_bytes([table[i], table[i + 1]]));
    let a = read(index);
    a + (((read(index + 2) - a) * (position & 127)) >> 7)
}

struct Settings {
    cutoff: i32,
    attack_cutoff: i32,
    damping: i32,
    punch: i32,
    tone: i32,
}

impl Settings {
    fn from_controls(ctx: &ProcessCtx<'_>) -> Self {
        let word = |port| (ctx.ins.control(port).clamp(0., 1.) * 65535.).round() as u32;
        let pitch = (31 << 7) + (((word(1) as i32 - 32768) * 896) >> 15);
        let punch = word(2).pow(2) >> 16;
        let tone = word(3).pow(2) >> 16;
        let decay = 65535 - word(4);
        let decay_curve = ((decay.pow(2) >> 16) * decay) >> 18;
        Self {
            cutoff: interpolate(CUTOFF, pitch),
            attack_cutoff: interpolate(CUTOFF, pitch + (17 << 7)),
            damping: interpolate(DAMP, 32640 - decay_curve as i32),
            punch: (punch.pow(2) >> 24) as i32,
            tone: 512 + (tone as i32 >> 2) * 3,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct BassDrum {
    remaining: f64,
    up: u32,
    down: u32,
    down_delay: u32,
    pitch_delay: u32,
    low: i32,
    band: i32,
    output: i32,
    gate_high: u16,
    triggered: u16,
}

impl BassDrum {
    fn tick(&mut self, settings: &Settings) {
        self.up = self.up.wrapping_mul(3340) >> 12;
        self.down = self.down.wrapping_mul(3072) >> 12;
        if self.triggered != 0 {
            // A retrigger adds to the first pulse and restarts both delays.
            self.up += 275251;
            // Counting the trigger tick gives 1 ms for the second pulse and
            // 4 ms for the pitch transient at the drum's native rate.
            self.down_delay = 49;
            self.pitch_delay = 193;
            self.triggered = 0;
        }
        let mut excitation = self.up as i32;
        if self.down_delay > 0 {
            excitation += 16384;
            self.down_delay -= 1;
            if self.down_delay == 0 {
                self.down += 13763;
            }
        }
        excitation -= self.down as i32;
        self.pitch_delay = self.pitch_delay.saturating_sub(1);
        let mut cutoff = if self.pitch_delay > 0 {
            settings.attack_cutoff
        } else {
            settings.cutoff
        };
        let mut damping = settings.damping;
        if settings.punch != 0 {
            let envelope = if self.low > 4096 { self.low } else { 2048 };
            cutoff += ((envelope >> 4) * settings.punch) >> 9;
            damping += (envelope - 2048) >> 3;
        }
        let notch = excitation - ((self.band * damping) >> 15);
        self.low = (self.low + ((cutoff * self.band) >> 15)).clamp(-32768, 32767);
        self.band =
            (self.band + (cutoff.wrapping_mul(notch - self.low) >> 15)).clamp(-32768, 32767);
        let mixed = (excitation >> 4) + self.band;
        self.output += (mixed - self.output).wrapping_mul(settings.tone) >> 15;
    }
}

impl Unit for BassDrum {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let gates = ctx.ins.audio(0);
        let dc = ctx.ins.control(0);
        if ctx.ins.control(5) < 0.5 {
            *self = Self::zeroed();
            self.gate_high = u16::from(gates.last().copied().unwrap_or(dc) > 0.);
            ctx.outs.audio(0).fill(0.);
            return DoneAction::Nothing;
        }
        let settings = Settings::from_controls(ctx);
        let rate = ctx.audio.sample_rate.max(1.);
        for (i, sample) in ctx.outs.audio(0).iter_mut().enumerate() {
            let high = u16::from(gates.get(i).copied().unwrap_or(dc) > 0.);
            self.triggered |= u16::from(high != 0 && self.gate_high == 0);
            self.gate_high = high;
            // Average the held 48 kHz samples over this host sample interval.
            // A short gate between two drum ticks stays pending until the tick.
            let mut left = DRUM_RATE;
            let mut sum = 0.;
            while left > 0. {
                if self.remaining == 0. {
                    self.tick(&settings);
                    self.remaining = rate;
                }
                let width = left.min(self.remaining);
                sum += width * f64::from(self.output.clamp(-32768, 32767));
                self.remaining -= width;
                left -= width;
            }
            *sample = (sum / (DRUM_RATE * 32768.)) as f32;
        }
        DoneAction::Nothing
    }
}
