//! Two resonant drum modes and a third band-pass filter for the snare wires.

use super::{interpolate, pulse, words, BandPass, DrumClock, CUTOFF, DAMP};
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

struct Settings {
    cutoff: [i32; 3],
    damping: [i32; 3],
    gain: [i32; 2],
    snappy: u32,
    noise_decay: u32,
}

impl Settings {
    fn from_controls(ctx: &ProcessCtx<'_>) -> Self {
        let [frequency, tone, snappy, decay] = words(ctx);
        let note = (52 << 7) + (((frequency as i32 - 32768) * 896) >> 15);
        let resonance = (decay >> 5) as i32;
        let balance = (tone >> 2) as i32;
        Self {
            cutoff: [0, 12, 48].map(|semitones| interpolate(CUTOFF, note + (semitones << 7))),
            damping: [29000 + resonance, 26500 + resonance, 2000].map(|r| interpolate(DAMP, r)),
            gain: [22000 - balance, 22000 + balance],
            snappy: 512 + (snappy >> 1).min(28672),
            noise_decay: 4092 + (decay >> 14),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SnareDrum {
    clock: DrumClock,
    body: Snare,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Snare {
    filters: [BandPass; 3],
    up: u32,
    down: u32,
    overtone: u32,
    noise_envelope: u32,
    delay: u32,
    rng: u32,
}

impl Snare {
    fn tick(&mut self, settings: &Settings, trigger: bool) -> i32 {
        if trigger {
            self.delay = 49;
        }
        let delayed = u32::from(self.delay == 1);
        self.delay = self.delay.saturating_sub(1);
        let waiting = i32::from(self.delay != 0);
        let fundamental = pulse(&mut self.up, 1536, u32::from(trigger) * 491520)
            - pulse(&mut self.down, 3072, delayed * 32768)
            + waiting * 2621;
        let overtone = pulse(&mut self.overtone, 1200, delayed * 13107) + waiting * 13107;
        let envelope = pulse(
            &mut self.noise_envelope,
            settings.noise_decay,
            u32::from(trigger) * settings.snappy,
        );
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = i32::from((self.rng >> 16) as i16);
        let inputs = [fundamental, overtone, noise];
        let [first, second, wires] = std::array::from_fn(|i| {
            self.filters[i].step(inputs[i], settings.cutoff[i], settings.damping[i], -32767)
        });
        let first = first + (fundamental >> 4);
        let second = second + (overtone >> 4);
        ((first.wrapping_mul(settings.gain[0]) >> 15)
            + (second.wrapping_mul(settings.gain[1]) >> 15)
            + (envelope.wrapping_mul(wires) >> 15))
            .clamp(-32767, 32767)
    }
}

impl Unit for SnareDrum {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.body.rng = ctx.ins.control(6) as u32;
        ctx.outs.audio(0).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        if ctx.ins.control(5) < 0.5 {
            *self = Self::zeroed();
            self.body.rng = ctx.ins.control(6) as u32;
            self.clock.stop(ctx);
        } else {
            let settings = Settings::from_controls(ctx);
            self.clock
                .render(ctx, |trigger, _| self.body.tick(&settings, trigger));
        }
        DoneAction::Nothing
    }
}
