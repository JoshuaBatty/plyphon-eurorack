//! Grids' 5 × 5 drum map, density thresholds and Euclidean lookup patterns.
//! Each hardware clock advances one, three or six ticks of the 24 PPQN counter.

use bytemuck::{Pod, Zeroable};
use plyphon_unit::unit::{DoneAction, ProcessCtx, Unit};

const MAP: &[u8; 2400] = include_bytes!("tables/drum-map.u8");
const EUCLIDEAN: &[u8; 4096] = include_bytes!("tables/euclidean.u32le");
const GRID: [[usize; 5]; 5] = [
    [10, 8, 0, 9, 11],
    [15, 7, 13, 12, 6],
    [18, 14, 4, 5, 3],
    [23, 16, 21, 1, 2],
    [24, 19, 17, 20, 22],
];

fn drum_level(step: u32, lane: usize, x: u8, y: u8) -> u8 {
    let i = usize::from(x >> 6);
    let j = usize::from(y >> 6);
    let node = |i: usize, j: usize| MAP[GRID[i][j] * 96 + lane * 32 + step as usize];
    let mix = |a: u8, b: u8, t: u8| {
        ((u16::from(a) * u16::from(255 - t) + u16::from(b) * u16::from(t)) >> 8) as u8
    };
    mix(
        mix(node(i, j), node(i + 1, j), x << 2),
        mix(node(i, j + 1), node(i + 1, j + 1), x << 2),
        y << 2,
    )
}

struct Settings {
    x: u8,
    y: u8,
    density: [u8; 3],
    chaos: u8,
    euclidean: bool,
    length: [u32; 3],
    resolution: usize,
    output_clock: bool,
    gate_mode: bool,
    swing: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct DrumMap {
    step: u32,
    substep: u32,
    euclidean_step: [u32; 3],
    perturbation: [u32; 3],
    seed: u32,
    legacy_seed: u32,
    previous_resolution: u32,
    previous_clock: f32,
    previous_reset: f32,
    remaining: [u32; 6],
    phase: u32,
    period: u32,
}

impl DrumMap {
    fn random_byte(&mut self) -> u32 {
        self.seed = (self.seed >> 1) ^ (0u32.wrapping_sub(self.seed & 1) & 0xb400);
        self.seed >> 8
    }

    fn evaluate(&mut self, settings: &Settings, duration: u32) {
        let legacy = settings.resolution == 0;
        if !legacy || settings.gate_mode {
            self.remaining.fill(0);
        }
        if settings.output_clock {
            self.remaining[4] = duration;
        }
        self.random_byte();
        if self.substep != 0 || (settings.euclidean && !legacy && self.step % 2 == 1) {
            return;
        }

        let mut accents = 0;
        for lane in 0..3 {
            let (hit, accent) = if settings.euclidean {
                let len = settings.length[lane];
                let step = self.euclidean_step[lane] % len;
                self.euclidean_step[lane] = step;
                let index =
                    (((len - 1) * 32 + u32::from(settings.density[lane] >> 3)) * 4) as usize;
                let pattern = u32::from_le_bytes(EUCLIDEAN[index..index + 4].try_into().unwrap());
                (pattern & (1 << step) != 0, step == 0)
            } else {
                if self.step == 0 {
                    let random = if legacy {
                        self.legacy_seed = self
                            .legacy_seed
                            .wrapping_mul(1664525)
                            .wrapping_add(1013904223);
                        self.legacy_seed >> 24
                    } else {
                        self.random_byte()
                    };
                    let chaos = if settings.swing {
                        0
                    } else {
                        settings.chaos >> 2
                    };
                    self.perturbation[lane] = (random * u32::from(chaos)) >> 8;
                }
                let level = drum_level(self.step, lane, settings.x, settings.y)
                    .saturating_add(self.perturbation[lane] as u8);
                let hit = level > 255 - settings.density[lane];
                (hit, hit && level > 192)
            };
            if hit {
                self.remaining[lane] = duration;
            }
            if accent {
                accents |= 1 << lane;
                if !settings.output_clock {
                    self.remaining[3 + lane] = duration;
                }
            }
        }
        if settings.output_clock {
            if accents != 0 {
                self.remaining[3] = duration;
            }
            if (settings.euclidean && accents == 7) || (!settings.euclidean && self.step == 0) {
                self.remaining[5] = duration;
            }
        }
    }

    fn advance(&mut self, settings: &Settings, ticks: u32) {
        self.substep += ticks;
        while self.substep >= 3 {
            self.substep -= 3;
            let advance_euclidean = if settings.resolution == 0 {
                settings.euclidean
            } else {
                self.step.is_multiple_of(2)
            };
            if advance_euclidean {
                for (lane, position) in self.euclidean_step.iter_mut().enumerate() {
                    *position = position.wrapping_add(1);
                    if settings.resolution == 0 {
                        *position %= settings.length[lane];
                    }
                }
            }
            self.step = (self.step + 1) % 32;
        }
    }
}

impl Unit for DrumMap {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.seed = 0x21;
        self.legacy_seed = 1;
        self.period = 1 << 31;
        for lane in 0..6 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let clock = ctx.ins.audio(0);
        let reset = ctx.ins.audio(1);
        let byte = |i| (ctx.ins.control(i).clamp(0., 1.) * 255.).round() as u8;
        // The original twelve-input unit is also used by previously compiled banks.
        let option = |i| {
            if i < ctx.ins.len() {
                ctx.ins.control(i)
            } else {
                0.
            }
        };
        let settings = Settings {
            x: byte(2),
            y: byte(3),
            density: [4, 5, 6].map(byte),
            chaos: byte(7),
            euclidean: ctx.ins.control(8) >= 0.5,
            length: [9, 10, 11].map(|i| (ctx.ins.control(i) as u32).clamp(1, 32)),
            resolution: (option(12) as usize).min(3),
            output_clock: option(13) >= 0.5,
            gate_mode: option(14) >= 0.5,
            swing: option(16) >= 0.5,
        };
        if self.previous_resolution != settings.resolution as u32 {
            self.step = 0;
            self.substep = 0;
            self.euclidean_step.fill(0);
            self.previous_resolution = settings.resolution as u32;
        }
        let tempo = option(15).clamp(0., 240.);
        let internal = tempo >= 40.;
        let ticks = [3, 6, 3, 1][settings.resolution];
        let increment = (2147483648.0 * f64::from(tempo) * 24.0
            / (ctx.audio.sample_rate * 60.0 * f64::from(ticks)))
        .round() as u32;
        let duration = if settings.gate_mode {
            u32::MAX
        } else {
            (ctx.audio.sample_rate * 0.001).round().max(1.) as u32
        };
        for i in 0..ctx.outs.audio(0).len() {
            let rst = reset.get(i).copied().unwrap_or_else(|| ctx.ins.control(1));
            let clk = clock.get(i).copied().unwrap_or_else(|| ctx.ins.control(0));
            let (rising, falling) = if internal {
                let old = self.phase;
                let next = u64::from(self.phase) + u64::from(increment);
                let wrap = next >= u64::from(self.period);
                self.phase = if wrap {
                    (next % u64::from(self.period)) as u32
                } else {
                    next as u32
                };
                (wrap, old < self.period / 2 && self.phase >= self.period / 2)
            } else {
                (
                    clk > 0. && self.previous_clock <= 0.,
                    clk <= 0. && self.previous_clock > 0.,
                )
            };
            if falling && settings.gate_mode {
                self.remaining.fill(0);
            }
            if rst > 0. && self.previous_reset <= 0. {
                self.step = 0;
                self.substep = 0;
                self.euclidean_step.fill(0);
                if internal {
                    self.phase = 0;
                    self.evaluate(&settings, duration);
                } else if settings.resolution == 0 {
                    self.remaining.fill(0);
                }
            }
            if rising {
                let swing = if settings.swing && !settings.euclidean {
                    (i32::from(settings.chaos) * 43) >> 8
                } else {
                    0
                };
                let offset = if self.step & 2 == 0 { swing } else { -swing };
                self.period = ((128 + offset) as u32) << 24;
                self.evaluate(&settings, duration);
                self.advance(&settings, ticks);
            }
            self.previous_clock = clk;
            self.previous_reset = rst;
            for (lane, remaining) in self.remaining.iter_mut().enumerate() {
                ctx.outs.audio(lane)[i] = f32::from(*remaining > 0);
                *remaining = remaining.saturating_sub(1);
            }
        }
        DoneAction::Nothing
    }
}
