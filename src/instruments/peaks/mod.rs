//! The Peaks drums share pulse excitation, resonant filters and a 48 kHz clock.

mod functions;
mod metallic;
mod modulation;
mod pulses;
mod radio;
pub(crate) use functions::Functions;
mod snare;
mod tables;
pub(crate) use metallic::Drums;
pub(crate) use snare::SnareDrum;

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

fn words(ctx: &ProcessCtx<'_>) -> [u32; 4] {
    std::array::from_fn(|i| (ctx.ins.control(i + 1).clamp(0., 1.) * 65535.).round() as u32)
}

fn pulse(state: &mut u32, decay: u32, level: u32) -> i32 {
    *state = (state.wrapping_mul(decay) >> 12) + level;
    *state as i32
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BandPass {
    low: i32,
    band: i32,
}

impl BandPass {
    // The snare clips symmetrically. The bass drum uses the full signed range.
    fn step(&mut self, input: i32, cutoff: i32, damping: i32, floor: i32) -> i32 {
        self.outputs(input, cutoff, damping, floor).0
    }

    fn outputs(&mut self, input: i32, cutoff: i32, damping: i32, floor: i32) -> (i32, i32) {
        let notch = input - ((self.band * damping) >> 15);
        self.low = (self.low + ((cutoff * self.band) >> 15)).clamp(floor, 32767);
        let high = notch - self.low;
        self.band = (self.band + (cutoff.wrapping_mul(high) >> 15)).clamp(floor, 32767);
        (self.band, high)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrumClock {
    remaining: f64,
    output: i32,
    gate_high: u16,
    triggered: u16,
}

impl DrumClock {
    fn stop(&mut self, ctx: &mut ProcessCtx<'_>) {
        let gate = ctx
            .ins
            .audio(0)
            .last()
            .copied()
            .unwrap_or_else(|| ctx.ins.control(0));
        self.gate_high = u16::from(gate > 0.);
        ctx.outs.audio(0).fill(0.);
    }

    fn render(&mut self, ctx: &mut ProcessCtx<'_>, mut tick: impl FnMut(bool, i32) -> i32) {
        let gates = ctx.ins.audio(0);
        let dc = ctx.ins.control(0);
        let rate = ctx.audio.sample_rate.max(1.);
        for (i, sample) in ctx.outs.audio(0).iter_mut().enumerate() {
            let high = u16::from(gates.get(i).copied().unwrap_or(dc) > 0.);
            self.triggered |= u16::from(high != 0 && self.gate_high == 0);
            self.gate_high = high;
            // A short gate between two native ticks stays pending until the next tick.
            let mut left = DRUM_RATE;
            let mut sum = 0.;
            while left > 0. {
                let (advance, width) =
                    crate::dsp::held_sample_width(&mut self.remaining, rate, &mut left);
                if advance {
                    self.output = tick(self.triggered != 0, self.output);
                    self.triggered = 0;
                }
                sum += width * f64::from(self.output.clamp(-32768, 32767));
            }
            *sample = (sum / (DRUM_RATE * 32768.)) as f32;
        }
    }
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
        let [pitch, punch, tone, decay] = words(ctx);
        let pitch = (31 << 7) + (((pitch as i32 - 32768) * 896) >> 15);
        let punch = punch.pow(2) >> 16;
        let tone = tone.pow(2) >> 16;
        let decay = 65535 - decay;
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
    clock: DrumClock,
    body: Bass,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Bass {
    up: u32,
    down: u32,
    down_delay: u32,
    pitch_delay: u32,
    resonator: BandPass,
}

impl Bass {
    fn tick(&mut self, settings: &Settings, trigger: bool, previous: i32) -> i32 {
        if trigger {
            self.down_delay = 49;
            self.pitch_delay = 193;
        }
        let mut excitation = pulse(&mut self.up, 3340, u32::from(trigger) * 275251);
        if self.down_delay > 0 {
            excitation += 16384;
        }
        excitation -= pulse(
            &mut self.down,
            3072,
            u32::from(self.down_delay == 1) * 13763,
        );
        self.down_delay = self.down_delay.saturating_sub(1);
        self.pitch_delay = self.pitch_delay.saturating_sub(1);
        let mut cutoff = if self.pitch_delay > 0 {
            settings.attack_cutoff
        } else {
            settings.cutoff
        };
        let mut damping = settings.damping;
        if settings.punch != 0 {
            let low = self.resonator.low;
            let envelope = if low > 4096 { low } else { 2048 };
            cutoff += ((envelope >> 4) * settings.punch) >> 9;
            damping += (envelope - 2048) >> 3;
        }
        let mixed = (excitation >> 4) + self.resonator.step(excitation, cutoff, damping, -32768);
        previous + ((mixed - previous).wrapping_mul(settings.tone) >> 15)
    }
}

impl Unit for BassDrum {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.control(5) < 0.5 {
            *self = Self::zeroed();
            self.clock.stop(ctx);
        } else {
            let settings = Settings::from_controls(ctx);
            self.clock.render(ctx, |trigger, previous| {
                self.body.tick(&settings, trigger, previous)
            });
        }
        DoneAction::Nothing
    }
}
