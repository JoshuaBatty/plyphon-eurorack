//! Eurorack instruments for a Plyphon host. Register the native units before
//! loading the bundled SuperCollider synth definitions.

#![forbid(unsafe_code)]

mod dsp;
mod instruments;

use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef, UnitRegistry};
use plyphon_unit::unit::{unit_spec, BuiltUnit, Unit};
use plyphon_unit::BuildError;

struct Constructor<T> {
    rate: Rate,
    inputs: &'static [usize],
    outputs: usize,
    initial: fn() -> T,
}

impl<T: Unit> UnitDef for Constructor<T> {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != self.rate {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if !self.inputs.contains(&ctx.input_rates.len()) || ctx.num_outputs != self.outputs {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec((self.initial)()))
    }
}

fn install<T: Unit>(
    registry: &mut UnitRegistry,
    name: &str,
    inputs: &'static [usize],
    outputs: usize,
) {
    registry.register(
        name,
        Box::new(Constructor {
            rate: Rate::Audio,
            inputs,
            outputs,
            initial: T::zeroed,
        }),
    );
}

/// The collection in the standard SuperCollider binary SynthDef format.
pub const SYNTHDEFS: &[u8] = include_bytes!("../synthdefs/eurorack.scsyndef");

/// Parameter roles, control ranges and display names for the collection.
pub const METADATA: &[u8] = include_bytes!("../synthdefs/eurorack.json");

const PEAKS_FUNCTION: &str = "EurorackPeaksFunction";
const PEAKS_DRUMS: &str = "EurorackPeaksDrums";
const SNARE_DRUM: &str = "EurorackSnareDrum";
const BASS_DRUM: &str = "EurorackBassDrum";
const EDGES_TIMERS: &str = "EurorackEdgesTimers";
const EDGES_NOISE: &str = "EurorackEdgesNoise";
const YARNS_VOICE: &str = "EurorackYarnsVoice";
const YARNS_TUNING: &str = "EurorackYarnsTuning";
const YARNS_PART: &str = "EurorackYarnsPart";
const TIDES2_GENERATOR: &str = "EurorackTides2Generator";
const TIDES2_RAMPS: &str = "EurorackTides2Ramps";
const TIDES_GENERATOR: &str = "EurorackTidesGenerator";
const TIDES_OUTPUT: &str = "EurorackTidesOutput";
const ELEMENTS_BODY: &str = "EurorackElementsBody";
const ELEMENTS_STRIKE: &str = "EurorackElementsStrike";
const FRAME_SEQUENCE: &str = "EurorackFrameSequence";
const FRAMES_LFO: &str = "EurorackFramesLfo";
const FRAME_CURVES: &str = "EurorackFrameCurves";
const BLADES_CELL: &str = "EurorackBladesCell";
const RIPPLES: &str = "EurorackRipples";
const SHELVES: &str = "EurorackShelves";
const CROSS_MOD: &str = "EurorackCrossMod";
const WARPS_SHIFTER: &str = "EurorackWarpsShifter";
const WARPS_PANEL: &str = "EurorackWarpsPanel";
const WARPS_VOCODER: &str = "EurorackWarpsVocoder";
const STREAMS_PROCESSOR: &str = "EurorackStreamsProcessor";
const STREAMS_GAIN: &str = "EurorackStreamsGain";
const RESONATOR: &str = "EurorackResonator";
const TAPE: &str = "EurorackTape";
const CLOUDS_SPECTRAL: &str = "EurorackCloudsSpectral";
const CLOUDS_TAPE: &str = "EurorackCloudsTape";
const CLOUDS_ROOM: &str = "EurorackCloudsRoom";
const BEADS_RECORDER: &str = "EurorackBeadsRecorder";
const BEADS_SYNTH: &str = "EurorackBeadsSynth";
const BRANCHES: &str = "EurorackBranches";
const XY_GENERATOR: &str = "EurorackXYGenerator";
const T_RAMPS: &str = "EurorackTRamps";
const T_GENERATOR: &str = "EurorackTGenerator";
const DRUM_MAP: &str = "EurorackDrumMap";
const WAVETABLE: &str = "EurorackWavetable";
const SEQUENCE: &str = "EurorackSequence";
const STAGE_OSCILLATOR: &str = "EurorackStageOscillator";
const STAGE_CV: &str = "EurorackStageCv";
const SEGMENTS: &str = "EurorackSegments";
const FM_VOICE: &str = "EurorackFmVoice";

const RESONATOR_VOICE: &str = "EurorackResonatorVoice";
const OSCILLATOR_VOICE: &str = "EurorackOscillatorVoice";

/// Native unit names used internally by the bundled instruments.
pub const UNITS: &[&str] = &[
    RESONATOR,
    TAPE,
    DRUM_MAP,
    WAVETABLE,
    SEQUENCE,
    SEGMENTS,
    STAGE_CV,
    STAGE_OSCILLATOR,
    FM_VOICE,
    RESONATOR_VOICE,
    OSCILLATOR_VOICE,
    BRANCHES,
    T_GENERATOR,
    T_RAMPS,
    XY_GENERATOR,
    BLADES_CELL,
    RIPPLES,
    SHELVES,
    CROSS_MOD,
    BASS_DRUM,
    EDGES_NOISE,
    STREAMS_GAIN,
    FRAME_CURVES,
    YARNS_VOICE,
    YARNS_TUNING,
    YARNS_PART,
    TIDES_OUTPUT,
    TIDES_GENERATOR,
    ELEMENTS_STRIKE,
    ELEMENTS_BODY,
    TIDES2_RAMPS,
    TIDES2_GENERATOR,
    WARPS_SHIFTER,
    SNARE_DRUM,
    FRAMES_LFO,
    BEADS_SYNTH,
    PEAKS_DRUMS,
    WARPS_VOCODER,
    PEAKS_FUNCTION,
    CLOUDS_SPECTRAL,
    CLOUDS_ROOM,
    CLOUDS_TAPE,
    WARPS_PANEL,
    EDGES_TIMERS,
    BEADS_RECORDER,
    STREAMS_PROCESSOR,
    FRAME_SEQUENCE,
];

/// Adds the collection's native unit generators to a host's registry.
pub fn register(registry: &mut UnitRegistry) {
    install::<instruments::yarns::part::Part>(registry, YARNS_PART, &[19, 25], 8);
    install::<instruments::yarns::Oscillator>(registry, YARNS_VOICE, &[4, 6], 1);
    install::<instruments::yarns::tuning::Tuning>(registry, YARNS_TUNING, &[9], 4);
    registry.register(
        ELEMENTS_BODY,
        Box::new(instruments::elements::body::Constructor),
    );
    install::<instruments::elements::Strike>(registry, ELEMENTS_STRIKE, &[6], 3);
    install::<instruments::edges::DigitalOscillator>(registry, EDGES_NOISE, &[2, 3, 4], 1);
    install::<instruments::edges::timers::Timers>(registry, EDGES_TIMERS, &[7], 3);
    install::<instruments::streams::processor::Processor>(registry, STREAMS_PROCESSOR, &[7], 3);
    install::<instruments::streams::Compressor>(registry, STREAMS_GAIN, &[5], 1);
    install::<instruments::frames::sequence::Sequence>(registry, FRAME_SEQUENCE, &[21], 5);
    registry.register(
        FRAME_CURVES,
        Box::new(Constructor {
            rate: Rate::Control,
            inputs: &[17, 18],
            outputs: 4,
            initial: || instruments::frames::Curves,
        }),
    );
    install::<instruments::frames::PolyLfo>(registry, FRAMES_LFO, &[6], 4);
    install::<instruments::tides2::generator::Generator>(registry, TIDES2_GENERATOR, &[12], 4);
    install::<instruments::tides2::Ramps>(registry, TIDES2_RAMPS, &[4], 4);
    install::<instruments::tides::generator::Generator>(registry, TIDES_GENERATOR, &[9, 10], 4);
    install::<instruments::tides::OutputStage>(registry, TIDES_OUTPUT, &[7], 2);
    install::<instruments::warps::panel::Panel>(registry, WARPS_PANEL, &[8], 2);
    install::<instruments::warps::CrossMod>(registry, CROSS_MOD, &[5], 1);
    install::<instruments::warps::vocoder::Vocoder>(registry, WARPS_VOCODER, &[4], 1);
    install::<instruments::warps::shifter::Shifter>(registry, WARPS_SHIFTER, &[8], 2);
    install::<instruments::peaks::Functions>(registry, PEAKS_FUNCTION, &[8], 1);
    install::<instruments::peaks::Drums>(registry, PEAKS_DRUMS, &[7], 1);
    install::<instruments::peaks::SnareDrum>(registry, SNARE_DRUM, &[7], 1);
    install::<instruments::peaks::BassDrum>(registry, BASS_DRUM, &[6], 1);
    install::<instruments::blades::Cell>(registry, BLADES_CELL, &[6], 1);
    install::<instruments::ripples::Ripples>(registry, RIPPLES, &[5], 7);
    install::<instruments::shelves::Shelves>(registry, SHELVES, &[11], 7);
    install::<dsp::modal_resonator::Resonator>(registry, RESONATOR, &[7, 8], 2);
    registry.register(
        CLOUDS_TAPE,
        Box::new(instruments::clouds::tape::Constructor),
    );
    registry.register(
        CLOUDS_ROOM,
        Box::new(instruments::clouds::room::Constructor),
    );
    registry.register(TAPE, Box::new(dsp::grain_buffer::Constructor));
    registry.register(
        CLOUDS_SPECTRAL,
        Box::new(instruments::clouds::spectral::Constructor),
    );
    registry.register(
        BEADS_RECORDER,
        Box::new(instruments::beads::recorder::Constructor),
    );
    registry.register(
        BEADS_SYNTH,
        Box::new(instruments::beads::synth::Constructor),
    );
    install::<instruments::branches::Branches>(registry, BRANCHES, &[8], 4);
    install::<instruments::marbles::XYGenerator>(registry, XY_GENERATOR, &[24, 27], 4);
    install::<instruments::marbles::TGenerator>(registry, T_RAMPS, &[14], 7);
    install::<instruments::marbles::TGenerator>(registry, T_GENERATOR, &[13], 3);
    install::<instruments::grids::DrumMap>(registry, DRUM_MAP, &[12, 17], 6);
    registry.register(WAVETABLE, Box::new(instruments::braids::Constructor));
    install::<instruments::marbles::Sequence>(registry, SEQUENCE, &[4], 1);
    install::<instruments::stages::oscillator::Oscillator>(registry, STAGE_OSCILLATOR, &[4], 2);
    install::<instruments::stages::cv::Cv>(registry, STAGE_CV, &[4], 2);
    install::<instruments::stages::Segments>(registry, SEGMENTS, &[22, 23], 2);
    install::<instruments::plaits::FmVoice>(registry, FM_VOICE, &[4], 2);
    registry.register(RESONATOR_VOICE, Box::new(instruments::rings::Constructor));
    registry.register(OSCILLATOR_VOICE, Box::new(instruments::plaits::Constructor));
}
