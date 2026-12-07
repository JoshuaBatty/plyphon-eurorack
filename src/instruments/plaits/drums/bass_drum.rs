//! Analog bass drum model.
//!
//! Behavioral simulation of circuits from classic drum machines.
//!
//! Engine parameters:
//! - *HARMONICS:* attack sharpness and amount of overdrive.
//! - *TIMBRE:* brightness.
//! - *MORPH:* decay time.
//!
//! Outputs:
//! - *OUT* signal: bridged T-network excited by a nicely shaped pulse.
//! - *AUX* signal: frequency-modulated triangle VCO, turned into a sine with a pair of diodes,
//!   and shaped by a dirty VCA.
//!
//! Without any signal patched to the *TRIG* input, a continuous tone is produced.

// Based on MIT-licensed code (c) 2016 by Emilie Gillet (emilie.o.gillet@gmail.com)

use super::*;
use super::{
    analog_bass_drum::AnalogBassDrum, overdrive::Overdrive, synthetic_bass_drum::SyntheticBassDrum,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in super::super) struct BassDrumEngine {
    analog_bass_drum: AnalogBassDrum,
    synthetic_bass_drum: SyntheticBassDrum,

    overdrive: Overdrive,
}

impl BassDrumEngine {
    pub(in super::super) fn init(&mut self) {
        *self = Self::zeroed();
        let sample_rate_hz = 48000.;
        self.analog_bass_drum.init(sample_rate_hz);
        self.synthetic_bass_drum.init(sample_rate_hz);
        self.overdrive.init();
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

        let attack_fm_amount = f32::min(parameters.harmonics * 4.0, 1.0);
        let self_fm_amount = (parameters.harmonics * 4.0 - 1.0).clamp(0.0, 1.0);
        let drive =
            f32::max(parameters.harmonics * 2.0 - 1.0, 0.0) * f32::max(1.0 - 16.0 * f0, 0.0);

        let sustain = !parameters.patched;

        self.analog_bass_drum.render(
            sustain,
            trigger,
            accent,
            f0,
            parameters.timbre,
            parameters.morph,
            attack_fm_amount,
            self_fm_amount,
            out,
        );

        self.overdrive.process(0.5 + 0.5 * drive, out);

        self.synthetic_bass_drum.render(
            rng,
            sustain,
            trigger,
            accent,
            f0,
            parameters.timbre,
            parameters.morph,
            if sustain {
                parameters.harmonics
            } else {
                0.4 - 0.25 * parameters.morph * parameters.morph
            },
            f32::min(parameters.harmonics * 2.0, 1.0),
            f32::max(parameters.harmonics * 2.0 - 1.0, 0.0),
            aux,
        );
    }
}
