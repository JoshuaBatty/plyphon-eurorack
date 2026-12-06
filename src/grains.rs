//! A stereo recording head and a fixed bank of overlapping grain readers.
//! A grain captures its length, speed, window and position on its trigger.
//! Freeze stops the recording head and preserves grains already in flight.

use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.input_rates.len() != 14 || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        let frames = (ctx.audio.sample_rate * 2.).clamp(1024., 384000.) as usize;
        Ok(unit_spec_aux(
            Tape {
                seed: 1,
                ..Tape::zeroed()
            },
            frames * 2 * size_of::<f32>(),
            align_of::<f32>(),
        ))
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Grain {
    position: f32,
    speed: f32,
    age: u32,
    duration: u32,
    window: f32,
    pan: f32,
    wave_phase: f32,
    wave_step: f32,
    attack: f32,
    sustain: f32,
    release: f32,
    smoothness: f32,
}

impl Grain {
    // Beads measures the attack and release minima in seconds. Each grain keeps
    // its own stage lengths when the shape knob moves during playback.
    fn set_beads_window(&mut self, length: f32, shape: f32, rate: f32) {
        let sustain = (1. - 3. * shape).max(0.);
        let mut attack = ((shape - 1. / 3.) * 1.5).max(0.);
        if attack < 0.5 {
            attack = 4. * attack.powi(3);
        }
        self.smoothness = 2. * attack.min(1. - attack);
        self.attack = (length * attack).max(0.0005 * rate * (1. + 3. * sustain));
        self.sustain = (length * sustain).max(2.);
        self.release = (length * (1. - attack) * (1. - sustain)).max(0.010 * rate);
        self.duration = (self.attack + self.sustain + self.release).ceil() as u32;
    }

    fn envelope(&self) -> f32 {
        let age = self.age as f32;
        if self.attack > 0. {
            let (t, base) = if age < self.attack {
                let t = age / self.attack;
                (t, t)
            } else if age < self.attack + self.sustain {
                return 1.;
            } else {
                let t = (1. - (age - self.attack - self.sustain) / self.release).clamp(0., 1.);
                (t, t.powi(4))
            };
            return base + (t * t * (3. - 2. * t) - base) * self.smoothness;
        }
        let phase = age / self.duration as f32;
        let triangle = 1. - (2. * phase - 1.).abs();
        if self.window < 0.5 {
            return (triangle / (0.01 + 1.98 * self.window)).min(1.);
        }
        let hann = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
        triangle + (hann - triangle) * (2. * self.window - 1.)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Tape {
    grains: [Grain; 32],
    write: u32,
    recorded: u32,
    seed: u32,
    until_trigger: f32,
    last_gate: f32,
    feedback: [f32; 2],
}

impl Unit for Tape {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }

    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let read = |i| ctx.ins.control(i);
        let l = ctx.ins.audio(0);
        let r = ctx.ins.audio(1);
        let triggers = ctx.ins.audio(2);
        let frozen = read(3) >= 0.5;
        let position = read(4).clamp(0., 1.);
        let length = (read(5).clamp(0.005, 1.) * ctx.audio.sample_rate as f32).round() as u32;
        let density = read(6).clamp(0., 80.);
        let speed =
            (read(7).clamp(-36., 36.) / 12.).exp2() * if read(11) >= 0.5 { -1. } else { 1. };
        let shape = read(8).clamp(0., 1.);
        let spread = read(9).clamp(0., 1.);
        let feedback = read(10).clamp(0., 0.98);
        let oscillator = read(12) >= 0.5;
        let beads = read(13) >= 0.5;
        let rate = ctx.audio.sample_rate as f32;
        let normalization = (density * length as f32 / rate).max(1.).sqrt().recip();
        let buffer = ctx.aux.f32_mut();
        let frames = buffer.len() / 2;
        let Some((left, right)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        if frames < 2 {
            left.fill(0.);
            right.fill(0.);
            return DoneAction::Nothing;
        }
        for i in 0..left.len() {
            if !frozen {
                let index = self.write as usize * 2;
                for (lane, signal) in [
                    l.get(i).copied().unwrap_or_else(|| read(0)),
                    r.get(i).copied().unwrap_or_else(|| read(1)),
                ]
                .into_iter()
                .enumerate()
                {
                    let v = signal + self.feedback[lane] * feedback;
                    buffer[index + lane] = if v.is_finite() { v.clamp(-4., 4.) } else { 0. };
                }
                self.write = (self.write + 1) % frames as u32;
                self.recorded = (self.recorded + 1).min(frames as u32);
            }
            let trigger = triggers.get(i).copied().unwrap_or_else(|| read(2));
            let manual = trigger > 0. && self.last_gate <= 0.;
            self.last_gate = trigger;
            let automatic = density > 0. && self.until_trigger <= 0.;
            if automatic || manual {
                if let Some(slot) = self
                    .grains
                    .iter_mut()
                    .find(|grain| grain.age >= grain.duration)
                {
                    self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let random = (self.seed >> 8) as f32 / 16777216.;
                    let offset = (position + spread * (random - 0.5) * 0.25).clamp(0., 1.);
                    let guard = 1. + (speed - 1.).max(0.) * length as f32;
                    let history = self.recorded.saturating_sub(1) as f32;
                    let delay = (guard + offset * (history - guard).max(0.)).min(history);
                    *slot = Grain {
                        position: (self.write as f32 - 1. - delay).rem_euclid(frames as f32),
                        speed,
                        age: 0,
                        duration: length.max(2),
                        window: shape,
                        pan: (random - 0.5) * spread,
                        wave_phase: 0.,
                        wave_step: if oscillator { 110. * speed / rate } else { 0. },
                        ..Grain::zeroed()
                    };
                    if beads {
                        slot.set_beads_window(length as f32, shape, rate);
                    }
                }
                if automatic {
                    self.until_trigger += rate / density;
                }
            }
            if density > 0. {
                self.until_trigger = (self.until_trigger - 1.).max(-1.);
            }
            let mut pair = [0.; 2];
            for grain in &mut self.grains {
                if grain.age >= grain.duration {
                    continue;
                }
                let envelope = grain.envelope();
                let a = grain.position as usize % frames;
                let b = (a + 1) % frames;
                let frac = grain.position.fract();
                let wave = (grain.wave_phase * std::f32::consts::TAU).sin();
                for lane in 0..2 {
                    let at = |j| {
                        if j < self.recorded as usize {
                            buffer[2 * j + lane]
                        } else {
                            0.
                        }
                    };
                    let source = if grain.wave_step != 0. {
                        wave
                    } else {
                        at(a) + (at(b) - at(a)) * frac
                    };
                    let gain = if lane == 0 {
                        1. - grain.pan
                    } else {
                        1. + grain.pan
                    };
                    pair[lane] += gain * source * envelope;
                }
                grain.wave_phase = (grain.wave_phase + grain.wave_step).rem_euclid(1.);
                grain.position = (grain.position + grain.speed).rem_euclid(frames as f32);
                grain.age += 1;
            }
            self.feedback = pair.map(|s| (s * normalization).clamp(-4., 4.));
            left[i] = self.feedback[0];
            right[i] = self.feedback[1];
        }
        DoneAction::Nothing
    }
}
