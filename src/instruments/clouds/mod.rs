//! Clouds grain windows and stereo looping delay.

pub(crate) mod looping_delay;

pub(crate) fn gain(age: f32, duration: u32, window: f32) -> f32 {
    let phase = age / duration as f32;
    let triangle = 1. - (2. * phase - 1.).abs();
    if window < 0.5 {
        return (triangle / (0.01 + 1.98 * window)).min(1.);
    }
    let hann = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
    triangle + (hann - triangle) * (2. * window - 1.)
}
