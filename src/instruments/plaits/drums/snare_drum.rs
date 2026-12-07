//! Analog snare drum model.
//!
//! Engine parameters:
//! - *HARMONICS:* balance of the harmonic and noisy components.
//! - *TIMBRE:* balance between the different modes of the drum.
//! - *MORPH:* decay time.
//!
//! Outputs:
//! - *OUT* signal: bunch of bridged T-networks, one for each mode of
//!   the shell, excited by a nicely shaped pulse; plus some band-pass filtered noise.
//! - *AUX* signal: pair of frequency-modulated sine VCO, mixed with high-pass filtered noise.

// Based on MIT-licensed code (c) 2016 by Emilie Gillet (emilie.o.gillet@gmail.com)

use super::*;
use super::{analog_snare_drum::AnalogSnareDrum, synthetic_snare_drum::SyntheticSnareDrum};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in super::super) struct SnareDrumEngine {
    analog_snare_drum: AnalogSnareDrum,
    synthetic_snare_drum: SyntheticSnareDrum,
}

impl SnareDrumEngine {
    pub(in super::super) fn init(&mut self) {
        *self = Self::zeroed();
        let sample_rate_hz = 48000.;
        self.analog_snare_drum.init(sample_rate_hz);
        self.synthetic_snare_drum.init(sample_rate_hz);
    }

    #[inline]
    pub(in super::super) fn fill(
        &mut self,
        parameters: &Parameters,
        trigger: bool,
        accent: f32,
        rng: &mut u32,
        lanes: &mut [[f32; SIZE]; 2],
    ) {
        let [out, aux] = lanes;
        let f0 = frequency(parameters.note);

        let sustain = !parameters.patched;

        self.analog_snare_drum.render(
            rng,
            sustain,
            trigger,
            accent,
            f0,
            parameters.timbre,
            parameters.morph,
            parameters.harmonics,
            out,
        );

        self.synthetic_snare_drum.render(
            rng,
            sustain,
            trigger,
            accent,
            f0,
            parameters.timbre,
            parameters.morph,
            parameters.harmonics,
            aux,
        );
    }
}
