//! Weighted octave scales used by the X/Y output quantizers.
use bytemuck::{Pod, Zeroable};

const CHROMATIC: [f32; 12] = [
    0.0, 0.0833, 0.1667, 0.2500, 0.3333, 0.4167, 0.5000, 0.5833, 0.6667, 0.7500, 0.8333, 0.9167,
];
const RAAG: [f32; 12] = [
    0.0, 0.0752, 0.1699, 0.2630, 0.3219, 0.4150, 0.4918, 0.5850, 0.6601, 0.7549, 0.8479, 0.9069,
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Scale {
    pitch: [f32; 16],
    masks: [u32; 7],
}

impl Scale {
    pub(super) fn preset(index: usize) -> Self {
        let (notes, weights): (&[f32], &[u8]) = match index {
            1 => (
                &CHROMATIC,
                &[255, 16, 96, 128, 8, 64, 4, 192, 96, 16, 128, 16],
            ),
            2 => (&CHROMATIC, &[255, 4, 96, 4, 4, 140, 4, 192, 4, 96, 4, 4]),
            3 => (
                &[0.0, 0.1275, 0.2625, 0.4600, 0.5883, 0.7067, 0.8817],
                &[255, 128, 32, 8, 192, 64, 16],
            ),
            4 => (&RAAG, &[255, 128, 4, 4, 128, 64, 4, 192, 64, 4, 4, 64]),
            5 => (&RAAG, &[255, 4, 128, 64, 4, 128, 4, 192, 4, 64, 128, 4]),
            _ => (
                &CHROMATIC,
                &[255, 16, 96, 24, 128, 64, 8, 192, 16, 96, 24, 128],
            ),
        };
        Self::new(notes, weights)
    }

    pub(super) fn new(notes: &[f32], weights: &[u8]) -> Self {
        let second = weights
            .iter()
            .copied()
            .filter(|&w| w < 255)
            .max()
            .unwrap_or(0);
        let mut scale = Self::zeroed();
        scale.pitch[..notes.len()].copy_from_slice(notes);
        scale.masks = [0, 16, 32, 64, 128, 192.max(second), 255].map(|threshold| {
            weights
                .iter()
                .enumerate()
                .fold(0, |mask, (i, &w)| mask | (u32::from(w >= threshold) << i))
        });
        scale
    }

    pub(super) fn quantize(&self, value: f32, steps: f32, level: &mut u32) -> f32 {
        let position = (2.0 * steps - 1.0) * 7.0;
        let feedback = if position > *level as f32 {
            -0.25
        } else {
            0.25
        };
        *level = ((position + feedback + 0.5) as u32).min(7);
        if *level == 0 {
            return value;
        }
        let mut mask = self.masks[*level as usize - 1];
        let octave = value.trunc() - f32::from(value < 0.0);
        let fraction = value - octave;
        let mut lower = self.pitch[mask.ilog2() as usize] - 1.0;
        let mut upper = self.pitch[mask.trailing_zeros() as usize] + 1.0;
        while mask != 0 {
            let degree = self.pitch[mask.trailing_zeros() as usize];
            if fraction <= degree {
                upper = degree;
                break;
            }
            lower = degree;
            mask &= mask - 1;
        }
        octave
            + if fraction < (lower + upper) * 0.5 {
                lower
            } else {
                upper
            }
    }
}
