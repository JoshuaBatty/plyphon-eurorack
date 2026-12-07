//! Wavetables and interpolation shared by the Peaks audio and modulation modes.

pub(super) const SINE: &[u8; 2050] = include_bytes!("tables/sine.i16le");
pub(super) const EXPO: &[u8; 514] = include_bytes!("tables/expo.u16le");
pub(super) const DECAY: &[u8; 1028] = include_bytes!("tables/env-increments.u32le");

pub(super) fn interpolate_phase(table: &[u8; 514], phase: u32) -> u32 {
    let i = (phase >> 24) as usize;
    let at = |n: usize| u32::from(u16::from_le_bytes([table[2 * n], table[2 * n + 1]]));
    let a = at(i);
    (a + ((at(i + 1).wrapping_sub(a).wrapping_mul((phase >> 8) & 65535)) >> 16)) & 65535
}
