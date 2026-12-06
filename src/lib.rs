//! Eurorack instruments for a Plyphon host. Register the native units before
//! loading the bundled SuperCollider synth definitions.

#![forbid(unsafe_code)]

mod drum_map;
mod grains;
mod oscillators;
mod random_sequence;
mod resonator;
mod segments;

use plyphon_dsp::rate::Rate;
use plyphon_unit::unit::registry::{BuildContext, UnitDef, UnitRegistry};
use plyphon_unit::unit::{unit_spec, BuiltUnit, Unit};
use plyphon_unit::BuildError;

struct Constructor<T> {
    inputs: usize,
    outputs: usize,
    initial: fn() -> T,
}

impl<T: Unit> UnitDef for Constructor<T> {
    fn build(&self, ctx: &BuildContext<'_>) -> Result<BuiltUnit, BuildError> {
        if ctx.rate != Rate::Audio {
            return Err(BuildError::UnsupportedRate(ctx.rate));
        }
        if ctx.input_rates.len() != self.inputs || ctx.num_outputs != self.outputs {
            return Err(BuildError::WrongInputCount);
        }
        Ok(unit_spec((self.initial)()))
    }
}

fn install<T: Unit>(registry: &mut UnitRegistry, name: &str, inputs: usize, outputs: usize) {
    registry.register(
        name,
        Box::new(Constructor {
            inputs,
            outputs,
            initial: T::zeroed,
        }),
    );
}

/// Linearly interpolates a little-endian table with a guard sample at its end.
fn table(bytes: &[u8], index: f32) -> f32 {
    let i = (index as usize).min(bytes.len() / 4 - 2);
    let at = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    at(i) + (at(i + 1) - at(i)) * (index - i as f32)
}

/// The collection in the standard SuperCollider binary SynthDef format.
pub const SYNTHDEFS: &[u8] = include_bytes!("../synthdefs/eurorack.scsyndef");

/// Parameter roles, control ranges and display names for the collection.
pub const METADATA: &[u8] = include_bytes!("../synthdefs/eurorack.json");

const RESONATOR: &str = "EurorackResonator";
const TAPE: &str = "EurorackTape";
const DRUM_MAP: &str = "EurorackDrumMap";
const WAVETABLE: &str = "EurorackWavetable";
const SEQUENCE: &str = "EurorackSequence";
const SEGMENTS: &str = "EurorackSegments";
const FM_VOICE: &str = "EurorackFmVoice";

/// Native unit names used internally by the bundled instruments.
pub const UNITS: &[&str] = &[
    RESONATOR, TAPE, DRUM_MAP, WAVETABLE, SEQUENCE, SEGMENTS, FM_VOICE,
];

/// Adds the collection's native unit generators to a host's registry.
pub fn register(registry: &mut UnitRegistry) {
    install::<resonator::Resonator>(registry, RESONATOR, 7, 2);
    registry.register(TAPE, Box::new(grains::Constructor));
    install::<drum_map::DrumMap>(registry, DRUM_MAP, 12, 6);
    install::<oscillators::Wavetable>(registry, WAVETABLE, 5, 1);
    install::<random_sequence::Sequence>(registry, SEQUENCE, 4, 1);
    install::<segments::Segments>(registry, SEGMENTS, 22, 2);
    install::<oscillators::FmVoice>(registry, FM_VOICE, 4, 2);
}
