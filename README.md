# plyphon-eurorack

A standalone Rust library for Plyphon based on Émilie Gillet's Eurorack
instruments. It includes seven native audio units, 27 compiled SuperCollider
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
| Rings | One modal voice with the original stiffness and damping tables, odd/even outputs, strum and external excitation. String models and internal polyphony are pending. |
| Shades | Three signed gains, input offsets and three cumulative mix taps. |
| Braids | Scanned wavetable banks and the 2-D wave map using the original sample data. Other macro-oscillator engines are pending. |
| Plaits | Oversampled two-operator FM, main and sub outputs, and original sine and ratio tables. Other engines are pending. |
| Grids | Original 25-node topographic map, Euclidean rhythms, accents and resets. Each incoming clock edge advances one sequencer step. |
| Marbles | Clocked gate and CV generator with a seed and sixteen-value déjà vu loop. Gate models, scale learning and the full clock generator are pending. |
| Stages | One group with up to six ramp, hold or step segments, programmable loop and active-segment output. Hardware jack grouping and chaining are pending. |
| Clouds | Stereo two-second recording, freeze, up to 32 overlapping pitched grains, feedback and reverb. Alternate firmware playback modes are pending. |
| Beads | Stereo grain recording, seed input, original attack/sustain/release window curves, reverse playback and internal sine grains. Quality modes and the hardware wavetable set are pending. |
| Elements | Bow, blow and strike exciters feeding a modal body with stereo space. Exciter and reverb models are host implementations. |
| Branches | Two Bernoulli routers with bias, toggle and latch. |
| Edges | Three pulse voices and a fourth selectable waveform. |
| Frames | Interpolation between two editable four-channel frames and a summed mix. |
| Peaks | Two channels with envelope, resettable LFO, kick and snare models. |
| Tides | Variable-slope envelope or oscillator with unipolar, bipolar and gate outputs. |
| Tides 2018 | Four related outputs with variable phase, ratio or amplitude. |
| Yarns | Four preallocated note/gate pairs converted to pitch CV and gates. The host handles MIDI input and voice allocation. |
| Streams | Two dynamics channels with VCA, envelope follower and compressor responses. |
| Warps | Crossfade, folding, ring modulation, comparison and channel vocoder. |
| Blades | Two driven morphing filters with continuously variable parallel-to-series routing. |
| Blinds | Four bipolar gain stages with an optional cumulative mix. |
| Ears | External-input gain, envelope follower and gate. A physical contact mic can supply the input. |
| Kinks | Inversion, rectification, min/max, noise and sample-and-hold. |
| Links | A multiple, a two-input sum and a three-input average. |
| Ripples | Two-pole band-pass and low-pass, four-pole low-pass and a gain-controlled output. |
| Shelves | Low and high shelving bands and two parametric bands. |
| Veils | Four variable-response VCAs with optional cascaded mixing. |
| Volts | Physical 5 V power adapter. It has no audio or control signal to process. |

The analogue paths implement signal behavior. Component tolerance, saturation
and noise have not been measured against hardware. The sample-level firmware
comparison currently covers the start of one Rings impulse response at
48 kHz.

## Build and test

`cargo test` from this directory runs the offline Plyphon renders. The compiled
bank ships in the crate. To edit its graphs, add the absolute path of
`synthdefs/classes` to the SuperCollider language configuration's
`includePaths`. Run `sclang -D synthdefs/build.scd` from this directory.
The generator writes `synthdefs/eurorack.scsyndef`. Edit the adjacent
`eurorack.json` when a public control or signal role changes.

## Source and licenses

The firmware tables and algorithms come from Émilie Gillet's
[eurorack source at f4cfa76](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86).
The original [module manuals](https://pichenettes.github.io/mutable-instruments-documentation/)
describe the physical instruments. This software collection is distributed
under GPL-3.0-or-later. See [`LICENSE`](LICENSE) and [`THIRD-PARTY.md`](THIRD-PARTY.md).
