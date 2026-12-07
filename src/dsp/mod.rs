//! Signal processing used by more than one instrument.

pub(crate) mod filter;
pub(crate) mod grain_buffer;
pub(crate) mod modal_resonator;

/// Interpolates a 97-entry octave table at 1/128-semitone pitch resolution.
/// Returns the top-octave value and the number of octave shifts to apply.
pub(crate) fn octave_increment(
    pitch: i32,
    first_note: i32,
    read: impl Fn(usize) -> u32,
) -> (u32, u32) {
    let octave = 12 * 128;
    let relative = (pitch - first_note * 128).min(octave - 1);
    let position = relative.rem_euclid(octave) as u32;
    let i = (position >> 4) as usize;
    let base = read(i);
    let value = base + (((read(i + 1) - base) * (position & 15)) >> 4);
    (value, (-relative.div_euclid(octave)) as u32)
}

/// Linearly interpolates a little-endian table with a guard sample at its end.
pub(crate) fn table(bytes: &[u8], index: f32) -> f32 {
    let i = (index as usize).min(bytes.len() / 4 - 2);
    let at = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    at(i) + (at(i + 1) - at(i)) * (index - i as f32)
}

/// Converts a pitch interval to a frequency ratio at the 1/256-semitone resolution
/// of the original coarse and fine pitch tables.
pub(crate) fn semitones_to_ratio(semitones: f32) -> f32 {
    let pitch = semitones + 128.;
    ((pitch.floor() - 128.) / 12.).exp2() * ((pitch.fract() * 256.).floor() / (12. * 256.)).exp2()
}

/// Soft-limits a resonator’s two pickups with one shared peak follower.
pub(crate) fn limit_pickups(pair: [f32; 2], peak_state: &mut f32, gain: f32) -> [f32; 2] {
    let [l, r] = pair.map(|x| gain * x);
    let peak = l.abs().max(r.abs()).max((r - l).abs());
    *peak_state += (peak - *peak_state) * if peak > *peak_state { 0.05 } else { 0.00002 };
    let limit = |x: f32| {
        let x = x * 0.8 / (*peak_state).max(1.0);
        x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
    };
    [limit(l), limit(r)]
}

/// Reads one audio sample or the scalar value of a lower-rate inlet.
pub(crate) fn inlet(ctx: &plyphon_unit::unit::ProcessCtx<'_>, port: usize, sample: usize) -> f32 {
    ctx.ins
        .audio(port)
        .get(sample)
        .copied()
        .unwrap_or_else(|| ctx.ins.control(port))
}
