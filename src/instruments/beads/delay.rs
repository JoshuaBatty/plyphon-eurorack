//! Clocked and free-running eight-tap delays and overlapping heads for frozen slices.
use super::{
    recorder::{Frame, Media, Parameters},
    seed_clock::uniform,
};
use crate::dsp::{
    filter::{fast_tangent, Filter},
    lookup_pitch_ratio,
};
use bytemuck::{Pod, Zeroable};

const DIVISORS: [f32; 22] = [
    16., 16., 8., 8., 4., 4., 2., 2., 1., 1., 1., 1., 2., 3., 4., 6., 8., 10., 12., 16., 16., 16.,
];
const WINDOW: i32 = 2048 * 1024;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Clock {
    interval: [f32; 2],
    average: f32,
    fade: f32,
    increment: f32,
    jitter: f32,
    scheduled: u32,
    elapsed: u32,
    rotate: u32,
}
impl Clock {
    fn init(&mut self, rate: f32) {
        self.average = rate * 0.25;
        self.interval = [self.average; 2];
        self.fade = 1.;
        self.increment = 1. / (rate * 0.02);
        self.jitter = 1.;
    }
    fn tick(&mut self, rising: bool, rate: f32) {
        self.elapsed = self.elapsed.saturating_add(1);
        self.fade = (self.fade + self.increment).min(1.);
        if rising {
            if self.elapsed < (rate * 4.) as u32 {
                let d = self.elapsed as f32;
                let big = (d - self.interval[1]).abs() > rate * 0.001;
                let small = (self.average - self.interval[1]).abs() > self.jitter * rate * 0.001;
                if big {
                    self.average = d;
                    self.jitter = 1.;
                } else {
                    self.average += (d - self.average) * 0.1;
                    self.jitter = (self.jitter * 0.95).max(0.05);
                }
                self.scheduled |= u32::from(big || small);
            }
            self.elapsed = 0;
        }
        if self.scheduled != 0 && self.fade >= 1. {
            self.rotate ^= 1;
            self.interval = [self.interval[1], self.average];
            self.fade = 0.;
            self.increment = (2. / self.average).clamp(1. / (rate * 0.25), 1. / (rate * 0.02));
            self.scheduled = 0;
        }
    }
    fn retrigger(&self) -> bool {
        self.fade == 0. && self.elapsed == 0
    }
    fn slot(&self, i: usize) -> (f32, f32) {
        let ix = i ^ self.rotate as usize;
        (
            self.interval[ix],
            if ix == 1 { self.fade } else { 1. - self.fade },
        )
    }
}

fn triangle(phase: f32, pw: f32) -> f32 {
    if phase < pw {
        phase * (1. / pw)
    } else {
        1. - (phase - pw) * (1. / (1. - pw))
    }
}

fn interp(values: [f32; 6], shape: f32) -> f32 {
    let at = shape * 5.;
    let i = at as usize;
    values[i] + (values[i + 1] - values[i]) * at.fract()
}

fn envelope(phase: f32, shape: f32, square: f32) -> f32 {
    if shape < 0.2 {
        square + (triangle(phase, 0.001) - square) * shape * 5.
    } else {
        triangle(phase, interp([0., 0.001, 0.01, 0.5, 0.75, 0.999], shape))
    }
}
fn hysteresis(state: &mut f32, input: f32) -> f32 {
    if input - *state > 0.0025 {
        *state = input - 0.0025;
    }
    if input - *state < -0.0025 {
        *state = input + 0.0025;
    }
    *state
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Head {
    start: i32,
    remaining: i32,
    mid: i32,
    phase: f32,
    step: f32,
    gain: f32,
}
impl Head {
    fn sample(&mut self, shape: f32, slave: bool) -> Tap {
        if self.remaining == 0 {
            return Tap::zeroed();
        }
        let x = if slave {
            interp([0., 0., 0., triangle(self.phase, 0.5), 0., 0.], shape)
        } else {
            envelope(
                self.phase,
                shape,
                (100. * triangle(self.phase, 0.5)).min(1.),
            )
        };
        let tap = Tap {
            delay: (self.start + self.remaining) << 10,
            gain: self.gain * x,
        };
        self.remaining -= 1;
        self.phase += self.step;
        tap
    }
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Tap {
    delay: i32,
    gain: f32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Delay {
    clock: Clock,
    heads: [[Head; 2]; 4],
    phases: [f32; 8],
    slice_count: [i32; 4],
    slice_index: [i32; 4],
    density: f32,
    density_filter: f32,
    shape: f32,
    position_filter: f32,
    multiplier: f32,
    walk: [f32; 3],
    motion: f32,
    freeze: u32,
    offset: [i32; 8],
    speed: f32,
    bandwidth: f32,
    filter: [Filter; 2],
}

impl Delay {
    pub(super) fn init(&mut self, rate: f32) {
        self.clock.init(rate);
        self.walk[2] = 1.;
        self.slice_count = [2; 4];
    }

    pub(super) fn controls(
        &mut self,
        m: &Media,
        p: &Parameters,
        gate: &[[u32; 2]; 12],
        rng: &mut u32,
    ) -> [[Tap; 8]; 12] {
        let max = m.frames * (if m.quality == 3 { 2 } else { 1 });
        let d_step = (hysteresis(&mut self.density_filter, p.density / 80.) - self.density) / 12.;
        let s_step = (p.shape * 0.995 - self.shape) / 12.;
        let w = &mut self.walk;
        w[0] += (if p.scatter <= 0. { 0.25 } else { 4. }) * (0.1 / m.output_rate) * 12.;
        if w[0] >= 1. {
            w[0] -= 1.;
            w[1] = w[2];
            w[2] = 2. * uniform(rng) - 1.;
        }
        let pos = 1.005
            * (p.time + p.scatter * (w[1] + (w[2] - w[1]) * (w[0] * w[0] * (3. - 2. * w[0]))))
                .clamp(0., 1.);
        std::array::from_fn(|t| {
            self.density += d_step;
            self.shape += s_step;
            let (ratios, gains) = if p.free_delay {
                let period =
                    (max as f32 * lookup_pitch_ratio(-(self.density - 0.5).abs() * 216.)).max(68.);
                self.clock.interval[0] +=
                    (period - self.clock.interval[0]) * (10. / period).clamp(0.005, 0.7);
                self.clock.interval[1] = self.clock.interval[0];
                self.clock.rotate = 0;
                self.clock.fade = 1.;
                self.motion += 0.17 / m.output_rate;
                if self.motion >= 1. {
                    self.motion -= 1.;
                }
                let v = 0.5 + 0.5 * (self.motion * std::f32::consts::TAU).sin();
                let odd = ((self.density - 0.5) * 25.).clamp(0., 1.) * (0.25 + 0.75 * v);
                ([1., 0.77], [1. - odd * 0.2, odd * 0.8])
            } else {
                self.clock.tick(gate[t][1] != 0, m.output_rate);
                let at = (self.density * 20.).clamp(0., 20.);
                let i = at as usize;
                let k = i & 1;
                let frac = ((at.fract() - 0.5) * (if self.density < 0.5 { 4. } else { 1.5 }) + 0.5)
                    .clamp(0., 1.);
                let mut r = [0.; 2];
                let mut g = [0.; 2];
                r[k] = 1. / DIVISORS[i];
                r[1 - k] = 1. / DIVISORS[i + 1];
                g[k] = 1. - frac;
                g[1 - k] = frac;
                (r, g)
            };
            let taps = if p.freeze {
                self.frozen(max, pos, ratios, gains)
            } else {
                self.live(max, pos, ratios, gains)
            };
            self.freeze = u32::from(p.freeze);
            taps
        })
    }
    fn frozen(&mut self, max: usize, pos: f32, ratios: [f32; 2], gains: [f32; 2]) -> [Tap; 8] {
        if self.freeze == 0 {
            self.heads.fill([Head::zeroed(); 2]);
        }
        if self.clock.retrigger() {
            let first = (1 - self.clock.rotate) as usize * 2;
            self.heads[first..first + 2].fill([Head::zeroed(); 2]);
        }
        let index = hysteresis(&mut self.position_filter, pos);
        let mut taps = [Tap::zeroed(); 8];
        for (i, heads) in self.heads.iter_mut().enumerate() {
            let slot = if heads[0].remaining == 0 {
                Some(0)
            } else if heads[0].remaining == heads[0].mid {
                Some(1)
            } else {
                None
            };
            if let Some(slot) = slot {
                let (interval, gain) = self.clock.slot(i / 2);
                let duration = ((interval * ratios[i % 2]) as i32).clamp(1, max as i32);
                let n = max as i32 / duration;
                if n != self.slice_count[i] {
                    self.slice_count[i] = n;
                    self.slice_index[i] = 0;
                }
                let value = index * n as f32 - 0.5;
                let h = if value > self.slice_index[i] as f32 {
                    -0.01
                } else {
                    0.01
                } * n as f32;
                self.slice_index[i] = ((value + h + 0.5) as i32).clamp(0, n - 1);
                heads[slot] = Head {
                    start: duration * self.slice_index[i] + 68,
                    remaining: duration,
                    mid: duration / 2,
                    phase: 0.,
                    step: 1. / duration as f32,
                    gain: gains[i % 2] * gain,
                };
            }
            taps[2 * i] = heads[0].sample(self.shape, false);
            taps[2 * i + 1] = heads[1].sample(self.shape, true);
        }
        taps
    }
    fn live(&mut self, max: usize, pos: f32, ratios: [f32; 2], gains: [f32; 2]) -> [Tap; 8] {
        if self.freeze != 0 {
            self.phases.fill(0.);
        }
        if self.clock.retrigger() {
            let first = (1 - self.clock.rotate) as usize * 4;
            self.phases[first..first + 4].fill(0.);
        }
        self.multiplier += (pos - self.multiplier) * 0.01;
        let mult = (self.multiplier * 15. + 1.).clamp(1., 16.);
        let fraction = (0.5 + 8. * (mult.fract() - 0.5)).clamp(0., 1.);
        let mut taps = [Tap::zeroed(); 8];
        for t in 0..8 {
            let group = t / 4;
            let ratio = (t / 2) % 2;
            let tap = t & 1;
            let idx = 2 * ratio + (if mult as i32 & 1 != 0 { tap } else { 1 - tap }) + 4 * group;
            let (interval, gain) = self.clock.slot(group);
            let time =
                (interval * ratios[ratio] * (mult as usize + tap) as f32).clamp(68., max as f32);
            let blend = if tap == 1 { fraction } else { 1. - fraction };
            taps[idx] = Tap {
                delay: (time * 1024.) as i32,
                gain: (gains[ratio] * blend * gain) * envelope(self.phases[idx], self.shape, 1.),
            };
            self.phases[idx] += 1. / time;
            if self.phases[idx] >= 1. {
                self.phases[idx] -= 1.;
            }
        }
        taps
    }

    pub(super) fn steps(&self, pitch: f32, bandwidth: f32, count: usize) -> [f32; 2] {
        [
            (lookup_pitch_ratio(pitch) - self.speed) / count as f32,
            (bandwidth - self.bandwidth) / count as f32,
        ]
    }

    pub(super) fn audio(
        &mut self,
        taps: &[Tap; 8],
        ratio: i32,
        steps: [f32; 2],
        mut read: impl FnMut(i32) -> Frame,
    ) -> Frame {
        self.speed += steps[0];
        self.bandwidth += steps[1];
        let mix = (100. * ((self.speed - 1.).abs() - 0.01)).clamp(0., 1.);
        let mut pair = [0.; 2];
        for (tap, phase) in taps.iter().zip(&mut self.offset) {
            let d = tap.delay / ratio;
            if d == 0 {
                continue;
            }
            *phase = (*phase + (1024. * (self.speed - 1.)) as i32).rem_euclid(WINDOW);
            if tap.gain == 0. {
                continue;
            }
            if mix > 0. {
                let delay = (d + WINDOW / 2).max(WINDOW + 1);
                let first = read(delay - *phase);
                let second = read(delay - (*phase + WINDOW / 2) % WINDOW);
                let f = *phase as f32 / WINDOW as f32;
                let tri = if f < 0.5 { 2. * f } else { 2. - 2. * f };
                for ch in 0..2 {
                    pair[ch] += (second[ch] + (first[ch] - second[ch]) * tri) * (tap.gain * mix);
                }
            }
            if mix < 1. {
                let raw = read(d);
                for ch in 0..2 {
                    pair[ch] += raw[ch] * (tap.gain * (1. - mix));
                }
            }
        }
        let bw = self.bandwidth;
        let amount = (2. * bw - 1.).abs();
        let octave = if bw < 0.5 {
            -7. + bw * 10.
        } else {
            -8. + (bw - 0.5) * 10.
        };
        let freq = 0.49 * lookup_pitch_ratio(12. * octave);
        let wet = amount * (2. - amount);
        let blend = wet * (2. - wet);
        std::array::from_fn(|ch| {
            self.filter[ch].configure(fast_tangent(freq), 1. + 16. * amount * freq);
            let (hp, _, lp) = self.filter[ch].multimode(pair[ch]);
            pair[ch] + ((if bw < 0.5 { lp } else { hp }) - pair[ch]) * blend
        })
    }
}
