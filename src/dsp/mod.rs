//! Signal processing used by more than one instrument.

pub(crate) const FM_SINE: &[u8; 4097 * 4] = include_bytes!("tables/fm-sine.f32le");
pub(crate) const FM_RATIOS: &[u8; 130 * 4] = include_bytes!("tables/fm-ratios.f32le");

pub(crate) mod delay;
pub(crate) mod filter;
pub(crate) mod grain_buffer;
pub(crate) mod modal_resonator;
pub(crate) mod ramp_extractor;
pub(crate) mod reverb;
pub(crate) mod string_loop;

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

/// Looks up the 48 kHz oscillator increment for a pitch in 1/128 semitones.
pub(crate) fn oscillator_increment_48k(pitch: i32) -> u32 {
    const TABLE: &[u8; 97 * 4] = include_bytes!("tables/oscillator-48k.u32le");
    let read = |i: usize| u32::from_le_bytes(TABLE[4 * i..][..4].try_into().unwrap());
    let (value, shifts) = octave_increment(pitch.min(16383), 116, read);
    value >> shifts
}

/// Linearly interpolates a little-endian table with a guard sample at its end.
pub(crate) fn table(bytes: &[u8], index: f32) -> f32 {
    let i = (index as usize).min(bytes.len() / 4 - 2);
    let at = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    at(i) + (at(i + 1) - at(i)) * (index - i as f32)
}

/// Advances the stmlib random generator and maps its word to a bipolar sample.
pub(crate) fn bipolar_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed as f32 * (2. / 4294967296.) - 1.
}

/// Converts a pitch interval to a frequency ratio at the 1/256-semitone resolution
/// of the original coarse and fine pitch tables.
pub(crate) fn semitones_to_ratio(semitones: f32) -> f32 {
    let pitch = semitones + 128.;
    ((pitch.floor() - 128.) / 12.).exp2() * ((pitch.fract() * 256.).floor() / (12. * 256.)).exp2()
}

/// Reads the original stmlib pitch table for clock increments that must match bit-for-bit.
pub(crate) fn lookup_pitch_ratio(semitones: f32) -> f32 {
    const PITCH: &[u8; 512 * 4] = include_bytes!("tables/pitch-ratio.f32le");
    let pitch = semitones.clamp(-128., 127.) + 128.;
    let word = |i: usize| f32::from_le_bytes(PITCH[4 * i..4 * i + 4].try_into().unwrap());
    word(pitch as usize) * word(256 + (pitch.fract() * 256.) as usize)
}

/// Interpolates between the two middle samples using their neighbours for slope.
pub(crate) fn hermite([xm1, x0, x1, x2]: [f32; 4], t: f32) -> f32 {
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    ((a * t - (w + a)) * t + c) * t + x0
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

/// Returns whether a native sample starts here and how long to hold it.
/// One host sample spans `native_rate` time units, one native sample `host_rate`.
/// Set `left` to the native rate at each host sample and carry `remaining` across calls.
pub(crate) fn held_sample_width(
    remaining: &mut f64,
    host_rate: f64,
    left: &mut f64,
) -> (bool, f64) {
    let tick = *remaining == 0.;
    if tick {
        *remaining = host_rate;
    }
    let width = left.min(*remaining);
    *remaining -= width;
    *left -= width;
    (tick, width)
}

/// Interpolates a signed 1,024-sample waveform with a guard sample at the end.
pub(crate) fn wave_1024(table: &[u8; 1025 * 2], phase: u32) -> i32 {
    let index = (phase >> 22) as usize;
    let at = |i: usize| i32::from(i16::from_le_bytes([table[2 * i], table[2 * i + 1]]));
    let a = at(index);
    a + (((at(index + 1) - a) * ((phase >> 6) & 65535) as i32) >> 16)
}

/// Compands a signed PCM sample through the eight-bit mu-law recording codec.
pub(crate) fn mulaw_pcm(pcm: i16) -> f32 {
    let signed = i32::from(pcm) >> 2;
    let biased = signed.abs().min(8159) + 33;
    let biased = biased.min(8191);
    let segment = (biased.ilog2() as i32 - 5).min(7);
    let mantissa = (biased >> (segment + 1)) & 15;
    let magnitude = (((mantissa << 3) + 132) << segment) - 132;
    (if signed < 0 { -magnitude } else { magnitude }) as f32 / 32768.
}
