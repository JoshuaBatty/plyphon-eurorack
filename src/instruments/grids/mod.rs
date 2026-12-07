//! Grids' 5 × 5 drum map, density thresholds and Euclidean lookup patterns.
//! A rising clock advances one map step. Reset takes effect before a coincident clock.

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

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct DrumMap {
    step: u32,
    euclidean: [u32; 3],
    perturbation: [u32; 3],
    seed: u32,
    last_clock: f32,
    last_reset: f32,
    remaining: [u32; 6],
}

impl Unit for DrumMap {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        self.seed = 1;
        for lane in 0..6 {
            ctx.outs.audio(lane).fill(0.);
        }
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let clock = ctx.ins.audio(0);
        let reset = ctx.ins.audio(1);
        let byte = |i| (ctx.ins.control(i).clamp(0., 1.) * 255.).round() as u8;
        let (x, y, chaos) = (byte(2), byte(3), byte(7) >> 2);
        let density = [byte(4), byte(5), byte(6)];
        let length = [9, 10, 11].map(|i| (ctx.ins.control(i) as u32).clamp(1, 32));
        let euclidean = ctx.ins.control(8) >= 0.5;
        let pulse = (ctx.audio.sample_rate * 0.001).round().max(1.) as u32;
        for i in 0..ctx.outs.audio(0).len() {
            let rst = reset.get(i).copied().unwrap_or_else(|| ctx.ins.control(1));
            let clk = clock.get(i).copied().unwrap_or_else(|| ctx.ins.control(0));
            if rst > 0. && self.last_reset <= 0. {
                self.step = 0;
                self.euclidean = [0; 3];
                self.remaining = [0; 6];
            }
            if clk > 0. && self.last_clock <= 0. {
                for lane in 0..3 {
                    let (hit, accent) = if euclidean {
                        let len = length[lane];
                        let step = self.euclidean[lane] % len;
                        let index = (((len - 1) * 32 + u32::from(density[lane] >> 3)) * 4) as usize;
                        let pattern =
                            u32::from_le_bytes(EUCLIDEAN[index..index + 4].try_into().unwrap());
                        self.euclidean[lane] = (step + 1) % len;
                        (pattern & (1 << step) != 0, step == 0)
                    } else {
                        if self.step == 0 {
                            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                            self.perturbation[lane] = ((self.seed >> 24) * u32::from(chaos)) >> 8;
                        }
                        let level = drum_level(self.step, lane, x, y)
                            .saturating_add(self.perturbation[lane] as u8);
                        let hit = level > 255 - density[lane];
                        (hit, hit && level > 192)
                    };
                    if hit {
                        self.remaining[lane] = pulse;
                    }
                    if accent {
                        self.remaining[3 + lane] = pulse;
                    }
                }
                self.step = (self.step + 1) % 32;
            }
            self.last_reset = rst;
            self.last_clock = clk;
            for (lane, remaining) in self.remaining.iter_mut().enumerate() {
                ctx.outs.audio(lane)[i] = f32::from(*remaining > 0);
                *remaining = remaining.saturating_sub(1);
            }
        }
        DoneAction::Nothing
    }
}
