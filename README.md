# plyphon-eurorack

A standalone Rust library for Plyphon based on Émilie Gillet's Eurorack
instruments. It includes native audio units, 27 compiled SuperCollider
synth definitions and metadata for hosts that display controls and route
audio or gates.

## Load the bank

Use the Plyphon revision pinned in `Cargo.toml`. Register the native units on
the controller before instantiating a definition. The built-in definitions
use consecutive output buses. Controls named `input_*` select audio buses.
Route unused inputs to a silent bus. A standalone host can read `METADATA`
for the palette names, parameter ranges and bus roles.

```rust
let (mut controller, _events, _audio) = plyphon::engine(Default::default());
plyphon_eurorack::register(controller.registry_mut());
let bank = plyphon::synthdef::read::parse(plyphon_eurorack::SYNTHDEFS).unwrap();
for (definition, _, _) in bank {
    controller.add_synthdef(definition);
}
```

## Play the resonator through an attenuverter

Send an impulse to `input_excitation` on `eurorack.rings`. Route its first
output to `input_a` on `eurorack.shades` and monitor the first output.
Set `gain_a` to 1 to hear the resonator, 0 to mute it, or −1 to invert it.
For internal excitation, send a rising gate to `input_strum`. The working
example in [the resonator test](tests/it/resonator.rs) assigns the audio
buses and renders this patch offline.

## Module coverage

The names below identify the original designs. The signal paths describe
what this version implements. The computer supplies clocks, audio, MIDI and
routing. Panel voltages are represented by floating-point signals.

| Original | Implemented signal path |
| --- | --- |
| [Rings](src/instruments/rings) | One modal or inharmonic string voice with strum and external excitation. The string has two pickups, dispersion, a curved bridge and a filtered noise pluck. Sympathetic strings, alternate modes and internal polyphony are pending. |
| [Shades](src/instruments/shades) | Original v3.0. Three attenuators or attenuverters, selectable reference jumpers and switched mix outputs. |
| [Braids](src/instruments/braids) | Wavetable banks, wave map, FM, feedback FM, chaotic FM, triple ring modulation and digital toy. These seven models support oscillator sync. Other macro oscillators are pending. |
| [Plaits](src/instruments/plaits) | Two-operator FM with sub output, or additive synthesis with 24 partials on the main output and eight organ drawbars on the auxiliary output. Other engines, trigger and low-pass gate are pending. |
| [Grids](src/instruments/grids) | Original 25-node topographic map, Euclidean rhythms, accents and resets. Each incoming clock edge advances one sequencer step. |
| [Marbles](src/instruments/marbles) | Clocked gate and CV generator with a seed and sixteen-value déjà vu loop. Gate models, scale learning and the full clock generator are pending. |
| [Stages](src/instruments/stages) | One group with up to six ramp, hold or step segments, programmable loop and active-segment output. Hardware jack grouping and chaining are pending. |
| [Clouds](src/instruments/clouds) | Stereo two-second recording, freeze, up to 32 overlapping pitched grains, feedback and reverb. Alternate firmware playback modes are pending. |
| [Beads](src/instruments/beads) | Stereo grain recording, seed input, original attack/sustain/release window curves, reverse playback and internal sine grains. Quality modes and the hardware wavetable set are pending. |
| [Elements](src/instruments/elements) | Bow, blow and strike exciters feeding a modal body with stereo space. Exciter and reverb models are host implementations. |
| [Branches](src/instruments/branches) | Two Bernoulli routers with bias, toggle and latch. |
| [Edges](src/instruments/edges) | Three pulse voices and a fourth selectable waveform. |
| [Frames](src/instruments/frames) | Interpolation between two editable four-channel frames and a summed mix. |
| [Peaks](src/instruments/peaks) | Two channels with envelope, resettable LFO, kick and snare models. |
| [Tides](src/instruments/tides) | Variable-slope envelope or oscillator with unipolar, bipolar and gate outputs. |
| [Tides 2018](src/instruments/tides2) | Four related outputs with variable phase, ratio or amplitude. |
| [Yarns](src/instruments/yarns) | Four preallocated note/gate pairs converted to pitch CV and gates. The host handles MIDI input and voice allocation. |
| [Streams](src/instruments/streams) | Two dynamics channels with VCA, envelope follower and compressor responses. |
| [Warps](src/instruments/warps) | Crossfade, folding, ring modulation, comparison and channel vocoder. |
| [Blades](src/instruments/blades) | Two driven morphing filters with continuously variable parallel-to-series routing. |
| [Blinds](src/instruments/blinds) | v6.0. Four bipolar multipliers with +5 V input normals, signed gain modulation and switched mix outputs. |
| [Ears](src/instruments/ears) | External-input gain, envelope follower and gate. A physical contact mic can supply the input. |
| [Kinks](src/instruments/kinks) | Inversion, rectification, min/max, noise and sample-and-hold. |
| [Links](src/instruments/links) | A multiple, a two-input sum and a three-input average. |
| [Ripples](src/instruments/ripples) | Two-pole band-pass and low-pass, four-pole low-pass and a gain-controlled output. |
| [Shelves](src/instruments/shelves) | Low and high shelving bands and two parametric bands. |
| [Veils](src/instruments/veils) | 2020 v11.0. Four VCAs with +8 V CV normals, CV amount sliders, positive offsets, variable response and switched mix outputs. |
| Volts | Physical 5 V power adapter. It has no audio or control signal to process. |

For mixer control mappings, voltage scales and clipping levels, see the
[mixer patch guide](src/dsp/mixer/README.md).
The analogue paths implement signal behavior. Component tolerance, saturation
and noise have not been measured against hardware. The sample-level firmware
comparisons cover Rings modal and string impulse responses at 48 kHz, five
fixed-point Braids models at 96 kHz and both Plaits harmonic outputs at its
47,872.34 Hz hardware clock. The comparisons use selected samples.

## Build and test

Run `cargo test --locked` for the offline Plyphon tests. Hosts load the
compiled bank directly. To edit an instrument, open its folder in the table
above. See [the architecture guide](ARCHITECTURE.md) for the folder layout,
bank rebuild command and render comparison.

## Source and licenses

The firmware tables and algorithms come from Émilie Gillet's
[eurorack source at f4cfa76](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86).
The original [module manuals](https://pichenettes.github.io/mutable-instruments-documentation/)
describe the physical instruments. This software collection is distributed
under GPL-3.0-or-later. See the [crate licence](LICENSE) and [upstream notices](licenses/README.md).
