//! Clouds grain windows, stereo looping delay, time stretch and spectral textures.

mod analysis;
mod grains;
pub(crate) mod looping_delay;
pub(crate) mod room;
pub(crate) mod spectral;
pub(crate) mod stretch;
pub(crate) mod tape;
mod tape_fx;

/// Reads a group of consecutive stereo frames, wrapping at the end of the recording.
fn samples<const N: usize>(tape: &[[f32; 2]], recorded: u32, first: i32) -> [[f32; 2]; N] {
    let mut i = first.rem_euclid(tape.len() as i32) as usize;
    std::array::from_fn(|_| {
        let frame = if i < recorded as usize {
            tape[i]
        } else {
            [0.; 2]
        };
        i += 1;
        if i == tape.len() {
            i = 0;
        }
        frame
    })
}

fn read_hermite(tape: &[[f32; 2]], recorded: u32, first: i32, t: f32) -> [f32; 2] {
    let frames = samples::<4>(tape, recorded, first);
    std::array::from_fn(|ch| crate::dsp::hermite(frames.map(|s| s[ch]), t))
}

pub(crate) fn gain(age: f32, duration: u32, window: f32) -> f32 {
    let phase = age / duration as f32;
    let triangle = 1. - (2. * phase - 1.).abs();
    if window < 0.5 {
        return (triangle / (0.01 + 1.98 * window)).min(1.);
    }
    let hann = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
    triangle + (hann - triangle) * (2. * window - 1.)
}

/// Compands a signed PCM sample through the eight-bit mu-law recording codec.
fn mulaw_pcm(pcm: i16) -> f32 {
    let signed = i32::from(pcm) >> 2;
    let biased = signed.abs().min(8159) + 33;
    let segment = (biased.ilog2() as i32 - 5).min(7);
    let mantissa = (biased >> (segment + 1)) & 15;
    let magnitude = (((mantissa << 3) + 132) << segment) - 132;
    (if signed < 0 { -magnitude } else { magnitude }) as f32 / 32768.
}
