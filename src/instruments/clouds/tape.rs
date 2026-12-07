//! Native tape media, block feedback, readers and output effects at 32 kHz.
use super::{
    grains::Grains,
    looping_delay::{LoopingDelay, Settings},
    stretch::{Stretch, StretchSettings},
    tape_fx::Effects,
};
use crate::dsp::{
    filter::{fast_tangent, Filter},
    held_sample_width, lookup_pitch_ratio,
};
use bytemuck::{Pod, Zeroable};
use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef};
use plyphon_unit::unit::{unit_spec_aux, BuiltUnit, DoneAction, ProcessCtx, Unit};
use plyphon_unit::BuildError;

type Frame = [f32; 2];
const BLOCK: usize = 32;
const MAX_FRAMES: usize = 118784 - 8;
#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const FIR:[f32;23]=[
    -6.928606892e-04,-5.894682972e-03,4.393903915e-04,5.352009980e-03,
    1.833575577e-03,-7.103853054e-03,-5.275577768e-03,7.999060050e-03,
    1.029879712e-02,-7.191125897e-03,-1.675763381e-02,3.628265970e-03,
    2.423749384e-02,4.020326715e-03,-3.208822586e-02,-1.775516900e-02,
    3.947412082e-02,4.200610725e-02,-4.553678524e-02,-9.270618476e-02,
    4.952442102e-02,3.157869177e-01,4.528032253e-01
];

fn resample(history: &[Frame], phase: usize, stride: usize) -> Frame {
    let mut out = [0.; 2];
    for (tap, x) in (phase..45).step_by(stride).zip(history) {
        let h = FIR[tap.min(44 - tap)];
        for ch in 0..2 {
            out[ch] += x[ch] * h;
        }
    }
    out.map(|x| x * stride as f32)
}

pub(super) struct Parameters {
    pub(super) mono: bool,
    pub(super) low: bool,
    pub(super) position: f32,
    pub(super) size: f32,
    pub(super) pitch: f32,
    pub(super) texture: f32,
    pub(super) density: f32,
    pub(super) spread: f32,
    feedback: f32,
    freeze: bool,
    mode: u32,
}

#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
struct Processor {
    write: u32,
    recorded: u32,
    tail_count: u32,
    tail: [[i16; 2]; 256],
    down: [Frame; 45],
    up: [Frame; 23],
    fb_filter: [Filter; 2],
    feedback: [Frame; BLOCK],
    freeze_lp: f32,
    effects: Effects,
    grains: Grains,
    looper: LoopingDelay,
    stretch: Stretch,
    previous_mode: u32,
}

impl Processor {
    fn block(&mut self, tape: &mut [Frame], input: &[Frame; BLOCK], p: &Parameters, trigger: bool) {
        if self.previous_mode != p.mode {
            self.looper = LoopingDelay::zeroed();
            self.stretch = Stretch::zeroed();
            self.grains = Grains::zeroed();
            self.effects.reset_tone_and_pitch();
            self.previous_mode = p.mode;
        }
        let frames = (if p.mono { 118784 } else { 65408 }) / (if p.low { 1 } else { 2 }) - 8;
        let tape = &mut tape[..frames];
        let count = if p.low { BLOCK / 2 } else { BLOCK };
        let mut native = [[0.; 2]; BLOCK];
        self.freeze_lp += (f32::from(p.freeze) - self.freeze_lp) * 0.0005;
        let gain = p.feedback * (1. - self.freeze_lp);
        let rec_rate = if p.low { 16000. } else { 32000. };
        let g = fast_tangent((20. + 100. * p.feedback * p.feedback) / rec_rate);
        for f in &mut self.fb_filter {
            f.configure(g, 1.);
        }
        for (i, input) in input.iter().enumerate() {
            let mut pair = *input;
            if p.mono {
                pair = [(pair[0] + pair[1]) * 0.5; 2];
            }
            for (ch, x) in pair.iter_mut().enumerate() {
                let fb = self.fb_filter[ch].multimode(self.feedback[i][ch]).0;
                let sum = gain * 1.4 * fb + *x;
                let limited = sum * (27. + sum * sum) / (27. + 9. * sum * sum);
                *x += gain * (limited - *x);
            }
            if p.low {
                self.down.rotate_right(1);
                self.down[0] = pair;
                if i % 2 == 1 {
                    native[i / 2] = resample(&self.down, 0, 1);
                }
            } else {
                native[i] = pair;
            }
        }
        let fast = !p.low
            && self.tail_count == 0
            && self.write >= 8
            && (self.write as usize) < frames - count;
        for input in &native[..count] {
            if p.freeze {
                if self.tail_count < 256 {
                    self.tail[self.tail_count as usize] = input.map(|x| (x * 32767.) as i16);
                    self.tail_count += 1;
                }
            } else {
                let mut pair = *input;
                if self.tail_count > 0 {
                    self.tail_count -= 1;
                    // The upstream 256-entry tail reads one past its end on the final, zero-weight sample.
                    if self.tail_count > 0 {
                        let tail = self.tail[256 - self.tail_count as usize];
                        for ch in 0..2 {
                            pair[ch] += (f32::from(tail[ch]) / 32768. - pair[ch])
                                * (self.tail_count as f32 / 256.);
                        }
                    }
                }
                tape[self.write as usize] = pair.map(|x| {
                    let pcm = (x * if fast { 32767. } else { 32768. }) as i16;
                    if p.low {
                        crate::dsp::mulaw_pcm(pcm)
                    } else {
                        f32::from(pcm) / 32768.
                    }
                });
                if p.mono {
                    tape[self.write as usize][1] = tape[self.write as usize][0];
                }
                self.write = (self.write + 1) % frames as u32;
                self.recorded = (self.recorded + 1).min(frames as u32);
            }
        }
        let head = self.write as usize;
        if p.mode == 0 {
            self.grains
                .render(tape, head, self.recorded, p, &mut native[..count], trigger);
        } else {
            let delay = Settings::new(32000., frames, p.position, p.size, p.pitch);
            let stretch = StretchSettings::new(32000., p.position, p.size, p.pitch);
            if p.mode == 1 {
                self.looper.clock(count as u32, trigger, &delay);
            }
            for (i, frame) in native[..count].iter_mut().enumerate() {
                let read_head = if p.freeze {
                    head
                } else {
                    (head + frames - count + 1 + i) % frames
                };
                *frame = if p.mode == 1 {
                    self.looper.read(
                        bytemuck::cast_slice(tape),
                        read_head as u32,
                        self.recorded,
                        &delay,
                        p.freeze,
                    )
                } else {
                    self.stretch.tick(
                        tape,
                        read_head as u32,
                        self.recorded,
                        &stretch,
                        trigger && i == 0,
                    )
                };
            }
        }
        let diffusion = if p.mode == 0 {
            ((p.texture - 0.75) * 4.).max(0.)
        } else {
            p.density
        };
        let shift = (p.mode == 1 && (!p.freeze || self.looper.synchronized()))
            .then(|| lookup_pitch_ratio(p.pitch));
        self.effects
            .configure(p.texture, p.feedback, shift.map(|_| p.size));
        for i in 0..BLOCK {
            let pair = if p.low {
                if i % 2 == 0 {
                    self.up.rotate_right(1);
                    self.up[0] = native[i / 2];
                }
                resample(&self.up, i % 2, 2)
            } else {
                native[i]
            };
            self.feedback[i] = self.effects.tick(pair, diffusion, shift, p.mode != 0);
        }
    }
}

pub(crate) struct Constructor;
impl UnitDef for Constructor {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.input_rates.len() != 13 || ctx.num_outputs != 2 {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec_aux(
            Tape::zeroed(),
            size_of::<Processor>() + MAX_FRAMES * size_of::<Frame>(),
            align_of::<Processor>(),
        ))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Tape {
    remaining: f64,
    input: [Frame; BLOCK],
    held: Frame,
    index: u32,
    quality: u32,
    high: u32,
    trigger: u32,
}

impl Unit for Tape {
    fn init(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        ctx.outs.audio(0).fill(0.);
        ctx.outs.audio(1).fill(0.);
        DoneAction::Nothing
    }
    fn process(&mut self, ctx: &mut ProcessCtx<'_>) -> DoneAction {
        let val = |i, max: f32| {
            let x = ctx.ins.control(i);
            if x.is_finite() {
                x.clamp(0., max)
            } else {
                0.
            }
        };
        let quality = val(3, 4.).round() as u32;
        let mode = val(11, 3.).round() as u32;
        let Some((l, r)) = ctx.outs.audio_pair(0, 1) else {
            return DoneAction::Nothing;
        };
        if quality == 0 || mode == 3 {
            l.fill(0.);
            r.fill(0.);
            self.quality = 0;
            return DoneAction::Nothing;
        }
        let (state, mem) = ctx.aux.f32_mut().split_at_mut(size_of::<Processor>() / 4);
        let state: &mut Processor = bytemuck::from_bytes_mut(bytemuck::cast_slice_mut(state));
        if self.quality != quality {
            *self = Self::zeroed();
            self.quality = quality;
            bytemuck::bytes_of_mut(state).fill(0);
        }
        let p = Parameters {
            mono: quality.is_multiple_of(2),
            low: quality >= 3,
            freeze: val(4, 1.) >= 0.5,
            position: val(5, 1.),
            size: val(6, 1.),
            density: val(7, 80.) / 80.,
            pitch: ctx.ins.control(8).clamp(-36., 36.),
            texture: val(9, 1.),
            spread: val(10, 1.),
            feedback: val(12, 1.),
            mode,
        };
        for (i, (left, right)) in l.iter_mut().zip(r).enumerate() {
            let at = |ch| {
                ctx.ins
                    .audio(ch)
                    .get(i)
                    .copied()
                    .unwrap_or_else(|| ctx.ins.control(ch))
            };
            let high = u32::from(at(2) > 0.);
            self.trigger |= u32::from(high > self.high);
            self.high = high;
            let mut time = 32000.;
            let mut sum = [0_f64; 2];
            while time > 0. {
                let (tick, width) =
                    held_sample_width(&mut self.remaining, ctx.audio.sample_rate, &mut time);
                if tick {
                    let index = self.index as usize;
                    self.held = state.feedback[index];
                    self.input[index] =
                        [at(0), at(1)].map(|x| f32::from((x * 32768.) as i16) / 32768.);
                    self.index = (self.index + 1) % BLOCK as u32;
                    if self.index == 0 {
                        state.block(
                            mem.as_chunks_mut::<2>().0,
                            &self.input,
                            &p,
                            self.trigger != 0,
                        );
                        self.trigger = 0;
                    }
                }
                for (s, v) in sum.iter_mut().zip(self.held) {
                    *s += f64::from(v) * width;
                }
            }
            [*left, *right] = sum.map(|s| (s / 32000.) as f32);
        }
        DoneAction::Nothing
    }
}
