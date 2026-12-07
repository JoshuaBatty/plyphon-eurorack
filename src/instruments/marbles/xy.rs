//! Three X sequences and one divided Y sequence, clocked by continuous ramps.
use super::{
    output::{Output, Sequence, Settings},
    ramp_extractor::RampExtractor,
    recorder::Recorder,
    scale::Scale,
};
use crate::dsp::inlet;
use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const DIVISORS: [u32; 12] = [64, 48, 32, 24, 16, 12, 8, 6, 4, 3, 2, 1];
const HASH: [u32; 3] = [0, 0xbeca55e5, 0xf0cacc1a];

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Divider {
    previous: f32,
    train: f32,
    limit: f32,
    ratio: f32,
    counter: u32,
    reset_pending: u32,
}

impl Divider {
    fn phase(&mut self, phase: f32, divisor: u32, reset: bool) -> f32 {
        self.reset_pending |= u32::from(reset);
        let mut frequency = phase - self.previous;
        self.previous = phase;
        if frequency < 0.0 {
            frequency += 1.0;
            if self.reset_pending != 0 {
                self.counter = 1;
                self.reset_pending = 0;
            }
            self.counter -= 1;
            if self.counter == 0 {
                self.train = phase;
                self.limit = divisor as f32;
                self.counter = divisor;
                self.ratio = (1.0 / divisor as f32) * 0.9999;
                frequency = 0.0;
            }
        }
        self.train = (self.train + frequency).min(self.limit);
        (self.train * self.ratio).fract()
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct XYGenerator {
    sequence: [Sequence; 4],
    outputs: [Output; 4],
    scales: [Scale; 7],
    external: RampExtractor,
    divider: Divider,
    seed: u32,
    previous_clock: u32,
    previous_reset: u32,
    external_active: u32,
    shifted: [u32; 3],
    control_phase: f32,
    recorder: Recorder,
    edit_mode: u32,
}

impl XYGenerator {
    fn load_scale(&mut self, slot: usize, scale: Scale) {
        self.scales[slot] = scale;
        for output in &mut self.outputs {
            output.reset_scale(slot);
        }
    }

    fn edit_scale(&mut self, action: u32, selected: usize, sr: f32) {
        if action == self.edit_mode {
            return;
        }
        if self.edit_mode == 1 {
            if let Some(scale) = self.recorder.finish() {
                self.load_scale(self.recorder.slot as usize, scale);
            }
        }
        match action {
            1 => self.recorder.start(selected, sr),
            2 => self.load_scale(selected, Scale::preset(selected)),
            _ => {}
        }
        self.edit_mode = action;
    }
}

impl Unit for XYGenerator {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.seed = ctx.ins.control(8) as u32;
        for seq in &mut self.sequence {
            seq.start(&mut self.seed);
        }
        self.scales = std::array::from_fn(Scale::preset);
        self.divider.counter = 1;
        self.divider.limit = 1.0;
        self.divider.ratio = 0.99999;
        for i in 0..4 {
            ctx.outs.audio(i).fill(0.0);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        // Phases T1/T2/T3, propagated reset, external X clock, its reset, register note.
        let mode = (ctx.ins.control(7) as usize).min(3);
        let scale = (ctx.ins.control(17) as usize).min(6);
        let edit = if ctx.ins.len() == 27 {
            (ctx.ins.control(24) as u32).min(2)
        } else {
            0
        };
        let sr = ctx.audio.sample_rate as f32;
        self.edit_scale(edit, scale, sr);
        if edit == 1 {
            let gain = if ctx.ins.control(23) > 0.0 {
                1.0
            } else {
                1.0 / 60.0
            };
            for i in 0..ctx.outs.audio(0).len() {
                let note = inlet(ctx, 25, i);
                self.recorder.process(note / 12.0, inlet(ctx, 26, i) > 0.0);
                for lane in 0..4 {
                    ctx.outs.audio(lane)[i] = note * gain;
                }
            }
            return DoneAction::Nothing;
        }
        if mode == 0 {
            for i in 0..4 {
                ctx.outs.audio(i).fill(0.0);
            }
            return DoneAction::Nothing;
        }
        let clock = (ctx.ins.control(9) as usize).min(4);
        let register = ctx.ins.control(10) > 0.0;
        let spread = ctx.ins.control(11).clamp(0.0, 1.0);
        let bias = ctx.ins.control(12).clamp(0.0, 1.0);
        let steps = ctx.ins.control(13).clamp(0.0, 1.0);
        let range = (ctx.ins.control(14) as usize).min(2);
        let memory = ctx.ins.control(15).clamp(0.0, 1.0);
        let length = (ctx.ins.control(16) as u32).clamp(1, 16);
        let y = Settings {
            spread: ctx.ins.control(18).clamp(0.0, 1.0),
            bias: ctx.ins.control(19).clamp(0.0, 1.0),
            steps: ctx.ins.control(20).clamp(0.0, 1.0),
            range: (ctx.ins.control(21) as usize).min(2),
            transpose: 0.0,
            memory: 0.0,
            length: 1,
        };
        let divisor = DIVISORS[(ctx.ins.control(22) as usize).min(11)];
        let gain = if ctx.ins.control(23) > 0.0 { 12.0 } else { 0.2 };
        let settings: [Settings; 4] = std::array::from_fn(|i| {
            if i == 3 {
                return y;
            }
            let amount = match mode {
                2 if i != 1 => -1.0,
                3 => i as f32 - 1.0,
                _ => 1.0,
            };
            Settings {
                spread: 0.5 + (spread - 0.5) * amount,
                bias: 0.5 + (bias - 0.5) * amount,
                steps: 0.5 + (steps - 0.5) * if register { 1.0 } else { amount },
                range,
                memory,
                length,
                transpose: 4.0 * spread * (bias - 0.5) * amount,
            }
        });
        let control_period = (sr / 6400.0).round().max(1.0) as u32;
        if clock == 4 && self.external_active == 0 {
            self.external.start(sr);
        }
        self.external_active = u32::from(clock == 4);
        for i in 0..ctx.outs.audio(0).len() {
            let mut reset = inlet(ctx, 3, i) > 0.0;
            let high = inlet(ctx, 4, i) > 0.0;
            let x_phases: [f32; 3] = match clock {
                0 => std::array::from_fn(|lane| inlet(ctx, lane, i)),
                4 => {
                    reset = inlet(ctx, 5, i) > 0.0 && self.previous_reset == 0;
                    [self.external.process::<false>(
                        sr,
                        [1, 1],
                        high,
                        self.previous_clock != 0,
                        &mut reset,
                    ); 3]
                }
                _ => [inlet(ctx, clock - 1, i); 3],
            };
            self.previous_clock = u32::from(high);
            self.previous_reset = u32::from(inlet(ctx, 5, i) > 0.0);
            let phases = [
                x_phases[0],
                x_phases[1],
                x_phases[2],
                self.divider.phase(x_phases[1], divisor, reset),
            ];
            let reg = (inlet(ctx, 6, i).clamp(-60.0, 60.0) / 120.0) + 0.5;
            let tick = self.control_phase <= 0.0;
            if tick {
                self.control_phase += sr;
            }
            self.control_phase -= 6400.0;
            for lane in 0..4 {
                let s = &settings[lane];
                let output = &mut self.outputs[lane];
                let replay = clock != 0 && (1..3).contains(&lane);
                if lane < 3 {
                    if self.shifted[lane] != 0 && !replay {
                        self.sequence[lane] = self.sequence[0];
                    }
                    self.shifted[lane] = u32::from(replay && register);
                }
                if reset {
                    self.sequence[lane].reset(s.length);
                }
                output.advance_steps(s.steps, control_period);
                let phase = phases[lane];
                let edge = output.wraps(phase);
                let recording = register && lane < 3;
                let rewrite = output.reacquiring(tick);
                if edge || rewrite {
                    let u = if replay {
                        let shift = match mode {
                            1 if recording => lane,
                            2 if recording && lane == 2 => 1,
                            _ => 0,
                        };
                        self.sequence[0].replay(shift, if recording { 0 } else { HASH[lane] })
                    } else {
                        if rewrite {
                            self.sequence[lane].rewrite(reg);
                        }
                        if edge {
                            self.sequence[lane].draw(&mut self.seed, s, recording.then_some(reg))
                        } else {
                            self.sequence[lane].replay(0, 0)
                        }
                    };
                    output.acquire(u, s, recording || !edge, &self.scales[scale], scale, edge);
                }
                ctx.outs.audio(lane)[i] = output.sample(phase) * gain;
            }
        }
        DoneAction::Nothing
    }
}
