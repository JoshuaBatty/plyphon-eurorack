//! Delay-addressed grains with transport-relative heads and pre-emptive voice fades.
use super::{
    allocator::fade_order,
    recorder::{Frame, Media, Parameters},
    seed_clock::{uniform, Seed},
    Envelope,
};
use crate::dsp::lookup_pitch_ratio;
use bytemuck::{Pod, Zeroable};

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Grain {
    delay: i32,
    speed: i32,
    remaining: i32,
    gains: [[f32; 2]; 2],
    stage: u32,
    phase: f32,
    step: f32,
    envelope: Envelope,
    fade: f32,
    decrement: f32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Grains {
    voices: [Grain; 32],
    priority: [u8; 32],
    interval: i32,
}

impl Grains {
    pub(super) fn init(&mut self) {
        self.priority = std::array::from_fn(|i| i as u8);
        self.interval = 1;
    }

    fn start(&mut self, m: &Media, p: &Parameters, seed: Seed, rng: &mut u32) {
        // Duration, pan, shape, pitch and time each consume their own random draws.
        uniform(rng);
        uniform(rng);
        let count = (self
            .voices
            .iter()
            .filter(|v| v.step > 0. && v.fade > 0.)
            .count()
            + 1) as f32;
        let spread = (p.scatter + 1. - seed.regularity).min(1.);
        let pan = 0.5 + (uniform(rng) - 0.5) * (0.5 * count * spread * uniform(rng)).min(1.);
        for _ in 0..4 {
            uniform(rng);
        }
        if p.scatter == 0. {
            uniform(rng);
        }
        let time = p.time + p.scatter * (uniform(rng) - p.time);
        let reverse = p.size < 0.3333333;
        let shortness = if reverse {
            p.size * 3. * (2. - p.size * 3.)
        } else {
            1. - 1.5 * (p.size - 0.3333333)
        };
        let mut duration = lookup_pitch_ratio((1.025 * shortness).min(1.) * -108.) * (4. * m.rate);
        let speed = lookup_pitch_ratio(p.pitch) * if reverse != p.reverse { -1. } else { 1. };
        let relative = speed - f32::from(!p.freeze);
        let mut delay = time * (m.frames as f32 - 514.) + 257. - seed.fraction * relative;
        if relative != 0. {
            duration = duration.min(m.frames as f32 / relative.abs());
        }
        if relative > 0. {
            delay = delay.max(duration * relative);
        }
        if relative < 0. {
            delay = delay.min(m.frames as f32 + duration * relative);
        }
        let amplitude = count.sqrt().recip();
        let weight = |t: f32| t * (2. - t) * amplitude;
        let rest = |t: f32| (1. - t) * (1. + t) * amplitude;
        let gains = if m.mono {
            [[rest(pan), 0.], [weight(pan), 0.]]
        } else if pan < 0.5 {
            let t = 2. * pan;
            [[amplitude, rest(t)], [0., weight(t)]]
        } else {
            let t = (1. - pan) * 2.;
            [[weight(t), 0.], [rest(t), amplitude]]
        };
        let envelope = Envelope::new(duration, p.shape, m.rate);
        self.voices[self.priority[0] as usize] = Grain {
            delay: (delay * 1024.) as i32,
            speed: (speed * 1024.) as i32,
            remaining: duration as i32,
            gains,
            stage: 0,
            phase: seed.fraction / envelope.attack,
            step: envelope.attack.recip(),
            envelope,
            fade: 1.,
            decrement: 0.,
        };
        let fades = fade_order(
            &mut self.priority,
            std::array::from_fn(|i| self.voices[i].remaining),
            self.interval,
            m.rate,
            p.monophonic,
        );
        self.interval = 0;
        for (&i, fade) in self.priority.iter().zip(fades) {
            let voice = &mut self.voices[i as usize];
            if fade > 0 && voice.remaining > fade {
                voice.decrement = 1. / fade as f32;
                voice.remaining = (voice.fade * fade as f32) as i32;
            }
        }
    }

    pub(super) fn tick(
        &mut self,
        media: &Media,
        p: &Parameters,
        seed: Option<Seed>,
        rng: &mut u32,
        mut read: impl FnMut(i32) -> Frame,
    ) -> Frame {
        if let Some(seed) = seed {
            self.start(media, p, seed, rng);
        }
        let mut out = [0.; 2];
        for voice in &mut self.voices {
            if voice.step == 0. || voice.fade <= 0. {
                continue;
            }
            voice.delay += if p.freeze { 0 } else { 1024 };
            voice.delay -= voice.speed;
            let tail = (media.frames as i32) << 10;
            if !(0..tail).contains(&voice.delay) {
                voice.step = 0.;
                voice.remaining = 0;
                continue;
            }
            let d = voice.delay.min(tail - voice.delay);
            let t = (d as f32 / (256. * 1024.)).min(1.);
            let ramp = t * t * (3. - 2. * t);
            let envelope =
                voice
                    .envelope
                    .sample(&mut voice.stage, &mut voice.phase, &mut voice.step);
            voice.fade -= voice.decrement;
            let pair = read(voice.delay).map(|x| (x * ramp) * (envelope * voice.fade.max(0.)));
            for (x, g) in out.iter_mut().zip(voice.gains) {
                *x += pair[0] * g[0] + pair[1] * g[1];
            }
            voice.remaining -= 1;
            if voice.step == 0. || voice.fade <= 0. {
                voice.remaining = 0;
            }
        }
        self.interval = self.interval.saturating_add(1);
        out
    }
}
