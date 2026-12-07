//! Signal processing used by more than one instrument.

pub(crate) mod grain_buffer;
pub(crate) mod modal_resonator;

/// Linearly interpolates a little-endian table with a guard sample at its end.
pub(crate) fn table(bytes: &[u8], index: f32) -> f32 {
    let i = (index as usize).min(bytes.len() / 4 - 2);
    let at = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    at(i) + (at(i + 1) - at(i)) * (index - i as f32)
}
