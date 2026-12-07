//! Vactrol memory, nonlinear response and the triggered pluck variant.
use super::processor::{dword, ABOVE_UNITY};
use crate::dsp::wave_1024;
use bytemuck::{Pod, Zeroable};

const COEFFICIENTS: &[u8] = include_bytes!("tables/lp-coefficients.u32le");
const GOMPERTZ: &[u8; 1025 * 2] = include_bytes!("tables/gompertz.i16le");

fn advance(value: i32, coefficient: i64) -> i32 {
    ((i64::from(value) * coefficient) >> 31) as i32
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vactrol {
    state: [i32; 4],
    excite: i32,
}

pub(super) struct Coefficients {
    attack: i64,
    fast_attack: i64,
    decay: i64,
    fast_decay: i64,
}

impl Coefficients {
    pub(super) fn new(shape: i32, linked_decay: Option<i32>, plucked: bool) -> Self {
        let (a, d) = if let Some(decay) = linked_decay {
            (128 + (shape >> 8), 128 + ((decay * 355) >> 16))
        } else if shape < 32768 {
            (128, 227 + ((shape * 196) >> 15))
        } else if shape < 49512 {
            (
                128 + (((shape - 32768) * 227) >> 15),
                423 - ((89 * (shape - 32768)) >> 15),
            )
        } else {
            (
                355 - ((shape - 49512) >> 7),
                384 - ((128 * (shape - 49512)) >> 15),
            )
        };
        let coefficient = |index: i32| i64::from(dword(COEFFICIENTS, index as usize));
        let fast_attack = coefficient(a - 128);
        let decay = coefficient(d);
        Self {
            attack: coefficient(a),
            fast_attack: if plucked {
                i64::from((fast_attack as i32).wrapping_shl(4))
            } else {
                fast_attack
            },
            decay: if plucked { decay } else { decay >> 1 },
            fast_decay: coefficient(d - 128),
        }
    }
}

impl Vactrol {
    pub(super) fn tick(
        &mut self,
        excite: i32,
        settings: &Coefficients,
        plucked: bool,
        trigger: bool,
        amount: i32,
        offset: i32,
    ) -> (i32, i32) {
        let Coefficients {
            attack,
            fast_attack,
            decay,
            fast_decay,
        } = *settings;
        let excite = excite.max(0);
        let s = &mut self.state;
        if plucked {
            // Two decaying pulses drive separate cutoff and gain responses.
            if trigger {
                s[0] = 32767 << 16;
                s[1] = 32767 << 16;
            }
            s[0] = s[0].wrapping_sub(advance(s[0], fast_decay));
            s[1] = s[1].wrapping_sub(advance(s[1], decay));
            let delta = s[0].wrapping_sub(s[2]);
            s[2] = s[2].wrapping_add(advance(
                delta,
                if delta > 0 { fast_attack } else { fast_decay },
            ));
            let delta = s[1].wrapping_sub(s[3]);
            let c = if delta > 0 { fast_attack } else { decay };
            let c = (c >> 1) + ((c * i64::from(delta).abs()) >> 31);
            s[3] = s[3].wrapping_add(advance(delta, c));
            let gain = wave_1024(GOMPERTZ, ((s[3] >> 2) as u32).wrapping_mul(3));
            return ((ABOVE_UNITY * gain) >> 15, i32::from((s[2] >> 16) as u16));
        }

        // Here the four states hold cell response, its trend, sensitivity and smoothed light.
        let delta = excite - self.excite;
        self.excite += advance(delta, if delta > 0 { 1 << 30 } else { decay << 1 });
        let input = ((65535 + offset + (amount >> 1)) >> 1) * self.excite;
        s[3] = s[3].wrapping_add(advance(input.wrapping_sub(s[3]), 67976239));
        let error = input.wrapping_sub(s[0]);
        let c = if error > 0 {
            if s[1] > 0 {
                attack + ((attack * i64::from(255 - (s[2] >> 23))) >> 6)
            } else {
                fast_attack
            }
        } else if s[1] < 0 {
            decay
        } else {
            fast_decay
        };
        s[0] = s[0].wrapping_add(advance(error, c));
        s[1] = s[1].wrapping_add(advance(error.wrapping_sub(s[1]), c));

        // The original Q31 saturation endpoint is the signed bit pattern 0x80000000.
        let sensitivity = if s[0] > 1 << 28 {
            i32::MIN
        } else {
            s[0].wrapping_shl(3)
        };
        let error = sensitivity.wrapping_sub(s[2]);
        s[2] = s[2].wrapping_add(advance(error, if error > 0 { 138132 } else { 1151 }));
        let overshoot = (s[3] >> 15).wrapping_mul(s[1] >> 15) >> 1;
        let index = (s[0] >> 1).wrapping_add(overshoot).clamp(0, (1 << 30) - 1);
        let gain = if index < 1 << 29 {
            wave_1024(GOMPERTZ, (index as u32) << 3)
        } else {
            32767
        };
        let cutoff = (index >> 14).min(32767);
        ((ABOVE_UNITY * gain) >> 15, (cutoff * cutoff) >> 15)
    }
}
