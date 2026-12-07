# plyphon-eurorack

A standalone Rust library for Plyphon based on Émilie Gillet's Eurorack
instruments. It includes native audio units, 27 compiled SuperCollider
synth definitions and metadata for hosts that display controls and route
audio or gates.

Browse the [illustrated module guide](MODULES.md) for photos of the original
hardware and a short description of what each module does.

## Load the bank

Use the Plyphon revision pinned in `Cargo.toml`. Register the native units on
the controller before instantiating a definition. The built-in definitions
use consecutive output buses. Controls named `input_*` select audio buses.
Route unused inputs to a silent bus or keep an optional jack's negative
bus default to use its built-in routing. A standalone host can read `METADATA`
for the palette names, parameter ranges and bus roles.

In a Rust application with Python scripting, keep the Plyphon controller
and audio renderer in Rust. Pass script parameters such as frequency in Hz
to the controller. Send sampled audio, gates and modulation through the
audio buses. The application chooses how Python calls into Rust.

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
what this version implements. The host supplies clocks, audio, notes and
routing. Audio and modulation are floating-point samples. Units and ranges
for individual controls are listed in the bank metadata.

| Original | Implemented signal path |
| --- | --- |
| [Rings](src/instruments/rings/README.md) | A chord string synth with six effects joins six resonator models including modal, dispersive and sympathetic strings, quantized chords, FM and string reverb. Use one to four voices with audio excitation, strums and an optional semitone input. |
| [Shades](src/instruments/shades) | Original v3.0. Three attenuators or attenuverters, selectable reference jumpers and switched mix outputs. |
| [Braids](src/instruments/braids) | All 48 macro oscillators, including virtual analog, wavetable and vocal synthesis, strings and winds, percussion, noise, digital modulation and Morse code. Frequency is in Hz. Timbre and Color have model-specific effects. Strike excites the voice and its attack-decay envelope. The envelope can modulate pitch, Timbre, Color and gain. Scale and root quantize pitch. Drift, Signature, sample rate and bit depth shape the output. See the [model selector](src/instruments/braids/controls.json) for the full list in host order. |
| [Plaits](src/instruments/plaits) | All 24 Plaits models with main and auxiliary outputs. The default is two-operator FM. [Model and control guide](src/instruments/plaits/README.md). |
| [Grids](src/instruments/grids) | Original drum map and Euclidean patterns. Choose one step per edge or 4, 8 or 24 clock pulses per quarter note. Outputs can follow the clock gate or emit 1 ms triggers. The internal BPM clock supports swing. The host supplies MIDI clocks and tap tempo. |
| [Marbles](src/instruments/marbles) | Seven T gate models, jitter, variable gate widths, external clock recovery, division and multiplication. The original patch mode remains the default. Optional X/Y modes provide distributions, shift registers, glide, six weighted factory scales, gated scale learning and a divided Y output. |
| [Stages](src/instruments/stages) | One group with up to six ramp, hold or step segments, programmable loop and active-segment output. Free-running LFO mode morphs from a descending saw through triangle and sine to a square wave. It uses `time1` for the period and `level1` for shape. The single-segment functions process the CV bus or `level1` with portamento, delayed sample and hold, or a 16-bit variable-rate delay. `response` sets the slew or delay time. Tap LFO and PLL oscillator lock to the trigger bus. Set the clock divider or multiplier with `response` and waveform with `level1`. Acquisition and rendering run in eight-sample groups. Instantiate a group on its own gate and output bus for each independent patch group. |
| [Clouds](src/instruments/clouds) | Four [native mono/stereo tape qualities](src/instruments/clouds/README.md#native-tape) with grain scheduling, diffusion, live pitch shift and tone filters, tapped looping delay, waveform-aligned time stretch, and [spectral textures](src/instruments/clouds/README.md#spectral-textures) with pitch shift, warp, freeze and gated glitches. All modes can feed the [original stereo reverb](src/instruments/clouds/README.md#stereo-reverb). |
| [Beads](src/instruments/beads) | [Four native recording media](src/instruments/beads/README.md#recorded-grains) with feedback, wow and flutter, [clocked multitap delay](src/instruments/beads/README.md#clocked-multitap-delay), reverse tape playback, sine grains and twelve factory wavetable banks. The factory synth mixes its oscillator with a [32-voice seed allocator](src/instruments/beads/README.md#factory-seeds), stereo reverb and two limiters. |
| [Elements](src/instruments/elements) | Native [mallet, plectrum and particle strikes](src/instruments/elements/README.md) with filtered impacts and direct strike bleed. Select **Elements** with `voice=1` for its 52-mode body, eight bowed waveguides, modulated side pickup and stereo reverb. The native voice includes the flow bow, granular air, reed tube, filtered noise and nine sampled strikes. |
| [Branches](src/instruments/branches) | Two Bernoulli routers with the firmware probability curve and shared random generator. Each channel has probability CV and independent toss/toggle and gate/latch modes. Gate 2 can follow gate 1. |
| [Edges](src/instruments/edges) | Three pulse voices and ten choices on the fourth output. Waves 4–6 are the original Galois, NES long and NES short noise sequences clocked at twice `freq_d`. **Band-limited triangle** (7) and **NES triangle** (8) blend tables across pitch zones. **Sine with sample hold** (9) runs an octave above `freq_d`. Its `sine_crush` control spans 0–1. The lower half gives full sample rate, and 1 holds each sample for 64 oscillator ticks. Select Timer pulses for three center-aligned oscillators or Timer sync A to B to reset the second voice on each wrap of the first. All four gates can be patched independently. |
| [Frames](src/instruments/frames) | Scan or clock up to 64 host-editable keyframes, with independent VCA response, frame-change pulses and a summed mix. Two endpoint controls per lane work without a buffer. Each lane has step, linear, quartic in, quartic out, sine and bounce transitions. Step changes at the midpoint. Bounce retains the original jumps on falling table intervals. Their size depends on the two gain values. [Poly LFO mode](src/instruments/frames/README.md) drives the same four lanes from coupled wavetable oscillators. |
| [Peaks](src/instruments/peaks) | Two channels with envelope, resettable LFO, kick and snare models. Either channel can play the original resonant bass drum, snare, metallic hi-hat or FM drum. FM frequency, sweep amount, decay and colour control the pitched hit, from overdrive to noise. The snare has frequency, tone, snappy (wire level) and decay controls. Each channel has an independent noise stream, seeded with 33 on A and 34 on B when selected. The [pulse, bouncing-ball, step, original envelope, LFO and Number Station modes](src/instruments/peaks/README.md) have separate controls for each channel. |
| [Tides](src/instruments/tides) | Variable-slope envelope or oscillator. Select the original 48 kHz two-pole filter and wavefolder for separate unipolar and bipolar curves. Both output stages use the same shaped ramp and gates. The original stage uses full fold drive below MIDI note 0 and pitch-dependent attenuation above it. The native control-rate generator adds attack/decay, cycling and gate-held attack/release with original shape tables, slope compression and end gates. Patch `input_clock` to track clock periods and recurring rhythms. `clock_ratio` selects unison at zero or one of eleven multipliers or their inverses. The audio range adds the original band-limited oscillator, five audio shaping curves and a phase-locked local oscillator that tracks the clock bus. |
| [Tides 2018](src/instruments/tides2) | Four related outputs with variable phase, ratio or amplitude. Original control ratios lock four ramps to the internal master cycle and change at each lane’s repeat period. Original audio ratios retune independently. Shift selects one of 21 groups in either bank, with unison at the center. The existing slope and shape controls turn these ramps into unipolar signals. The native generator adds attack/decay, cycle and gate-held attack/release in control and audio ranges. Its four output modes use the original shape tables, waveshaper, low-pass and folder. Gate mode gives the shaped output, reference shape, end of attack and end of release. External clock can drive the ramp or set the rate while the reset bus gates the envelope. In the control range, the end-of-attack and end-of-release buses output 0.0 or 1.0. |
| [Yarns](src/instruments/yarns) | Four allocated note/gate pairs. Each lane defaults to pitch CV. Select saw, 25% pulse, square, triangle or sine with `mode_a` through `mode_d`. Gated variants output silence and hold phase while the gate is low. The audio oscillators capture pitch and gate every 64 samples at 48 kHz. Bend and glide apply to both pitch CV and audio. Reference sets the CV zero point. Adaptive just intonation tunes new notes against a shared history of 16 held or released notes. The [arpeggiator and step sequencer](src/instruments/yarns/README.md) play held notes, preset or Euclidean rhythms, and phrases of up to 64 steps. Phrases support recording, overdub, transposition, rests, ties and slides. |
| [Streams](src/instruments/streams/README.md) | Two channels with AD/AR envelopes, vactrol and pluck responses, bipolar filter control, Lorenz modulation and hard/soft-knee sidechain compression. Hear the software low-pass gates or patch their gain and cutoff signals. VCA, follower and generic compressor patch modes are also available. |
| [Warps](src/instruments/warps) | [Original two-channel drive and carrier morph](src/instruments/warps/README.md#panel-morph), six oversampled cross-modulation algorithms, ten-band graph and original twenty-band vocoders, and a [frequency shifter](src/instruments/warps/README.md#frequency-shifter) with three internal carrier shapes, external carrier, sideband blend and feedback. |
| [Blades](src/instruments/blades) | Two driven morphing filters with soft clipping or wavefolding, independent resonance, pitch tracking, cutoff coupling and a single/parallel/series main output. |
| [Blinds](src/instruments/blinds) | v6.0. Four bipolar multipliers with +5 V input normals, signed gain modulation and switched mix outputs. |
| [Ears](src/instruments/ears) | External or contact-microphone audio, gain, envelope and gate. The threshold jumpers select 1, 2 or 4 V. Set gate_level to 1.6 for the 8 V output. The three attack and release presets use nominal software timings. |
| [Kinks](src/instruments/kinks) | Inversion, rectification, min/max, white noise and slope-triggered sample-and-hold. The sample input can use the noise jack internally. |
| [Links](src/instruments/links) | A multiple, a two-input sum and a three-input average. |
| [Ripples](src/instruments/ripples) | Four-integrator resonant filter with original BP2, LP2, LP4 and gain-controlled outputs. The 2020 routing adds overdrive, HP, and switchable two- or four-pole BP/LP. Pitch, bipolar FM, resonance and gain accept external CV. |
| [Shelves](src/instruments/shelves) | Four parallel EQ bands, global and per-band CV, a −6 dB input pad and two groups of low-, band- and high-pass outputs. |
| [Veils](src/instruments/veils) | 2020 v11.0. Four VCAs with +8 V CV normals, CV amount sliders, positive offsets, variable response and switched mix outputs. |
| Volts | Physical 5 V power adapter. It has no audio or control signal to process. |

For mixer control mappings, voltage scales and clipping levels, see the
[mixer patch guide](src/dsp/mixer/README.md).
The analogue paths implement signal behavior. Component tolerance, saturation
and noise have not been measured against hardware. The sample-level firmware
comparisons cover Rings modal and string impulse responses, a sympathetic pluck
and both pickups for all eleven quantized chords at 48 kHz, six
fixed-point Braids models at 96 kHz and both Plaits harmonic and waveshaping outputs at its
47,872.34 Hz hardware clock, including trigger and level-controlled low-pass
gate responses. The HARM comparison covers complete renders through changes in pitch,
spectral peaks and sync. The other voice comparisons use selected samples.
HARM consumes sync flags in two-sample pairs. When the second flag arrives in a
later host callback, the reset takes effect on that second sample.
The clock tests compare Grids patterns at three clock resolutions and
Marbles T gate streams at 32 kHz with the firmware cores. Branches advances
its random generator once per host sample. Marbles emits gates as soon as
the T generator produces them.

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
