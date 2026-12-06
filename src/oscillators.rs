//! Braids' scanned wavetables and Plaits' two-operator phase modulation voice.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const WAVES: &[u8; 256 * 129] = include_bytes!("waves.u8");
const BANKS: &[u8; 20 * 18] = include_bytes!("banks.u8");
const MAP: &[u8; 256] = include_bytes!("wave-map.u8");
const RATIOS: &[u8; 130 * 4] = include_bytes!("fm-ratios.f32le");
const SINE: &[u8; 641 * 4] = include_bytes!("sine.f32le");
const FIR: [f32; 4] = [0.02442415, 0.09297315, 0.16712938, 0.21547332];
const TURN: f32 = 4294967296.0;

fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn wave(index: u8, phase: u32) -> f32 {
    let address = usize::from(index) * 129 + (phase >> 25) as usize;
    let fraction = (phase & 0x01ff_ffff) as f32 / 33554432.;
    blend(
        f32::from(WAVES[address]),
        f32::from(WAVES[address + 1]),
        fraction,
    ) / 128.0
        - 1.0
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct Wavetable {
    phase: u32,
    gate: f32,
}

impl Unit for Wavetable {
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let increment = (ctx.ins.control(0).clamp(0., 20_000.) as f64 / ctx.audio.sample_rate
            * 2147483648.) as u32;
        let x = ctx.ins.control(1).clamp(0., 0.99999);
        let y = ctx.ins.control(2).clamp(0., 0.99999);
        let map = ctx.ins.control(3) >= 0.5;
        let (indices, xf, yf) = if map {
            let (x, y) = (x * 15., y * 15.);
            let i = x as usize * 16 + y as usize;
            (
                [MAP[i], MAP[i + 16], MAP[i + 1], MAP[i + 17]],
                x.fract(),
                y.fract(),
            )
        } else {
            let base = (y * 20.) as usize * 18;
            let offset = x * f32::from(BANKS[base]);
            let i = base + 1 + offset as usize;
            (
                [BANKS[i], BANKS[i + 1], BANKS[i], BANKS[i + 1]],
                offset.fract(),
                0.,
            )
        };
        let gates = ctx.ins.audio(4);
        let dc = ctx.ins.control(4);
        for (i, sample) in ctx.outs.audio(0).iter_mut().enumerate() {
            let gate = gates.get(i).copied().unwrap_or(dc);
            let sync = gate > 0. && self.gate <= 0.;
            self.gate = gate;
            *sample = 0.;
            for j in 0..2 {
                self.phase = self.phase.wrapping_add(increment);
                if j == 0 && sync {
                    self.phase = 0;
                }
                let [a, b, c, d] = indices.map(|id| wave(id, self.phase));
                *sample += 0.5 * blend(blend(a, b, xf), blend(c, d, xf), yf);
            }
        }
        DoneAction::Nothing
    }
}

fn sine_pm(phase: u32, pm: f32) -> f32 {
    let increment = ((pm + 32.) * (TURN / 64.)) as u32;
    let phase = phase.wrapping_add(increment.wrapping_mul(64));
    let index = (phase >> 23) as f32 + (phase << 9) as f32 / TURN;
    crate::table(SINE, index)
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct FmVoice {
    phase: [u32; 3],
    last: f32,
    fir: [f32; 2],
    previous: [f32; 4],
}

impl Unit for FmVoice {
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let hz = ctx.ins.control(0).clamp(1., 20_000.);
        let ratio = crate::table(RATIOS, ctx.ins.control(1).clamp(0., 1.) * 128.);
        let timbre = ctx.ins.control(2).clamp(0., 1.);
        let feedback = 2. * ctx.ins.control(3).clamp(0., 1.) - 1.;
        let modulator = hz * (ratio / 12.).exp2();
        let mod_note = 69. + 12. * (modulator / 440.).log2() - 24.;
        let taming = (1. - (mod_note - 72.) * 0.025).clamp(0., 1.);
        let rate = ctx.audio.sample_rate as f32 * 4.;
        let target = [
            hz / rate,
            (modulator / rate).min(0.5),
            2. * timbre * timbre * taming * taming,
            feedback,
        ];
        let Some((out, aux)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        let step: [f32; 4] =
            std::array::from_fn(|i| (target[i] - self.previous[i]) / out.len().max(1) as f32);
        for (main, sub) in out.iter_mut().zip(aux) {
            for (state, delta) in self.previous.iter_mut().zip(step) {
                *state += delta;
            }
            let [carrier, modulator, amount, feedback] = self.previous;
            let increment = (TURN * carrier) as u32;
            let phase_feedback = 0.5 * feedback.min(0.).powi(2);
            let mod_feedback = 0.25 * feedback.max(0.).powi(2);
            let mut head = self.fir;
            self.fir = [0.; 2];
            for j in 0..4 {
                self.phase[0] = self.phase[0].wrapping_add(increment);
                self.phase[1] = self.phase[1]
                    .wrapping_add((TURN * modulator * (1. + self.last * phase_feedback)) as u32);
                self.phase[2] = self.phase[2].wrapping_add(increment >> 1);
                let m = sine_pm(self.phase[1], mod_feedback * self.last);
                let c = sine_pm(self.phase[0], amount * m);
                let s = sine_pm(self.phase[2], amount * c * 0.25);
                self.last += 0.05 * (c - self.last);
                for (k, sample) in [c, s].into_iter().enumerate() {
                    head[k] += FIR[3 - j] * sample;
                    self.fir[k] += FIR[j] * sample;
                }
            }
            *main = head[0];
            *sub = head[1];
        }
        self.previous = target;
        DoneAction::Nothing
    }
}
