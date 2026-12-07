# plyphon-eurorack

A standalone Rust library for Plyphon based on Émilie Gillet's Eurorack
instruments. It includes native audio units, 27 compiled SuperCollider
synth definitions and metadata for hosts that display controls and route
audio or gates.

## Load the bank

Use the Plyphon revision pinned in `Cargo.toml`. Register the native units on
the controller before instantiating a definition. The built-in definitions
use consecutive output buses. Controls named `input_*` select audio buses.
Route unused inputs to a silent bus or keep an optional jack's negative
bus default to use its built-in routing. A standalone host can read `METADATA`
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
| [Rings](src/instruments/rings/README.md) | Six resonator models include modal, dispersive and sympathetic strings, quantized chords, FM and string reverb. Use one to four voices with audio excitation, strums and an optional semitone input. |
| [Shades](src/instruments/shades) | Original v3.0. Three attenuators or attenuverters, selectable reference jumpers and switched mix outputs. |
| [Braids](src/instruments/braids) | Wavetable banks, wave map, FM, feedback FM, chaotic FM, triple ring modulation, digital toy and **Harmonics (HARM)** (model 7). Models 8–11 add low-pass, peak, band-pass and high-pass oscillators. Timbre tunes their resonant sine and Color morphs the carrier shape. Models 12–24 add CSAW, Morph, Saw/Square, a sine/triangle wavefolder, dual Buzz, two sub-oscillators, two sync oscillators and four triple oscillators. Models 25–27 add VOSIM, a vowel oscillator with triggered consonants, and the five-filter vowel bank. The optional Strike input starts a new consonant. Sync resets models that support phase reset. HARM mixes twelve sine partials. Timbre moves the main spectral peak. Color sets the peak width and the level of a second peak. HARM runs on the original 96 kHz clock. Models 28 and 29 add the seven-saw swarm and the saw through a feedback comb filter. Models 30–31 scan a wave line or play a four-note wavetable chord. Models 32–36 generate filtered, twin-peaks, clocked, granular and particle noise. Models 37–38 send data through a quadrature oscillator or play the hidden Morse voice. Models 39–43 add struck bell, struck drum, kick, cymbal and snare. Strike retriggers them independently of oscillator sync. Other macro oscillators are pending. |
| [Plaits](src/instruments/plaits) | Two-operator FM with sub output, 24 additive partials with an eight-drawbar organ, **Waveshaping** (model 2) or **Filtered noise** (model 3). In Waveshaping, Morph skews a triangle, Harmonics blends five transfer curves and Timbre drives two wavefolders. The auxiliary output blends a sine with the second folder. Selecting Filtered noise starts two clocked noise sources with a repeatable per-instance sequence. Harmonics sweeps the main filter from low-pass through band-pass to high-pass and sets the spacing of two auxiliary bandpasses. Timbre sets the clock and Morph sets resonance. Trigger mode lowers the minimum clock rate by two octaves and syncs both noise sources. The low-pass gate defaults to **Open**. Route a pulse to `input_lpg` and select **Trigger** for a pluck, or select **Level CV** to control both outputs with a 0–1 amplitude signal. Decay sets the release and LPG colour opens the filter. **Wavetable** (model 4) scans 192 factory waves. Harmonics selects the bank and crossfade or stepped scanning, Timbre selects a row, and Morph selects a column. AUX quantizes the main output to 1/32 steps. **Granular formant** (5) uses two synchronized grainlets on OUT and a variable filter simulation on AUX. **Virtual analog** (6) mixes a variable pulse and saw on OUT and two hard-synced oscillators on AUX. **Bass drum** (7) and **Snare drum** (8) play the analog models on OUT and synthetic models on AUX. **Hi-hat** (9) pairs six square waves with a ring-modulated metallic sound. Select Trigger for drum strikes or Open for sustained tones. Level CV controls the sustain accent. **Chord** (10) selects eleven chords with Harmonics, inversions with Timbre and drawbar or wavetable tones with Morph. AUX carries the root. **Swarm** (11) spreads eight grain voices across pitches, with saws on OUT and sines on AUX. **Modal resonator** (12) excites 24 modes. **String resonator** (13) rotates three strings on strikes and blends curved-bridge and dispersive behavior across the Harmonics range. Both send their exciter to AUX and use their own decay. **Particles** (14) excites six resonant filters. Harmonics spreads their pitches, Timbre sets particle density, and Morph moves from a diffuse tail to narrow resonances. AUX outputs the impulses. **Speech** (15) blends a formant-filter voice, SAM vowels and LPC phonemes before selecting five word banks. Morph scans phonemes or words. Timbre shifts formants. Trigger plays a selected word with optional `speech_prosody` and `speech_speed`. AUX outputs the excitation. **Virtual analog VCF** (16) mixes a variable pulse and sub-oscillator. Timbre sets cutoff, Harmonics sets resonance and filter slope, and AUX outputs the high-pass signal. **Phase distortion** (17) selects the modulator ratio with Harmonics, depth with Timbre and symmetry with Morph. OUT synchronizes the modulator to the carrier. AUX leaves it free-running. **Six-operator FM** (18–20) contains three banks of 32 patches. Harmonics selects the patch, Timbre changes modulator levels and Morph scrubs the envelopes in Open mode or changes their speed in Trigger mode. Two alternating voices preserve the previous note’s release. The remaining 1.2 engines, custom wavetable data and internal pitch, timbre and morph envelopes are pending. |
| [Grids](src/instruments/grids) | Original drum map and Euclidean patterns. Choose one step per edge or 4, 8 or 24 clock pulses per quarter note. Outputs can follow the clock gate or emit 1 ms triggers. The internal BPM clock supports swing. The host supplies MIDI clocks and tap tempo. |
| [Marbles](src/instruments/marbles) | Seven T gate models, jitter, variable gate widths, external clock recovery, division and multiplication. The original patch mode remains the default. Optional X/Y modes provide distributions, shift registers, glide, six weighted factory scales, gated scale learning and a divided Y output. |
| [Stages](src/instruments/stages) | One group with up to six ramp, hold or step segments, programmable loop and active-segment output. Free-running LFO mode morphs from a descending saw through triangle and sine to a square wave. It uses `time1` for the period and `level1` for shape. Hardware jack grouping and chaining are pending. |
| [Clouds](src/instruments/clouds) | Stereo grains, tapped looping delay, waveform-aligned time stretch, and [spectral textures](src/instruments/clouds/README.md#spectral-textures) with pitch shift, warp, freeze and gated glitches. |
| [Beads](src/instruments/beads) | Stereo recording, reverse tape playback, sine grains and [twelve factory wavetable banks](src/instruments/beads/README.md). The factory synth mixes its continuous oscillator with seeded grains, stereo reverb and two limiters. |
| [Elements](src/instruments/elements) | Native [mallet, plectrum and particle strikes](src/instruments/elements/README.md) with filtered impacts and direct strike bleed. Select **Elements** with `voice=1` for its 52-mode body, eight bowed waveguides, modulated side pickup and stereo reverb. The native voice includes the flow bow, granular air, reed tube, filtered noise and nine sampled strikes. |
| [Branches](src/instruments/branches) | Two Bernoulli routers with the firmware probability curve and shared random generator. Each channel has probability CV and independent toss/toggle and gate/latch modes. Gate 2 can follow gate 1. |
| [Edges](src/instruments/edges) | Three pulse voices and ten choices on the fourth output. Waves 4–6 are the original Galois, NES long and NES short noise sequences clocked at twice `freq_d`. **Band-limited triangle** (7) and **NES triangle** (8) blend tables across pitch zones. **Sine with sample hold** (9) runs an octave above `freq_d`. Its `sine_crush` control spans 0–1. The lower half gives full sample rate, and 1 holds each sample for 64 oscillator ticks. The first three voices use pulse oscillators. Their hardware timer modes are pending. |
| [Frames](src/instruments/frames) | Two editable endpoints or a host buffer of up to 64 four-channel keyframes, plus a summed mix. Each lane has step, linear, quartic in, quartic out, sine and bounce transitions. Step changes at the midpoint. Bounce retains the original jumps on falling table intervals. Their size depends on the two gain values. [Poly LFO mode](src/instruments/frames/README.md) drives the same four lanes from coupled wavetable oscillators. |
| [Peaks](src/instruments/peaks) | Two channels with envelope, resettable LFO, kick and snare models. Either channel can play the original resonant bass drum, snare, metallic hi-hat or FM drum. FM frequency, sweep amount, decay and colour control the pitched hit, from overdrive to noise. The snare has frequency, tone, snappy (wire level) and decay controls. Each channel has an independent noise stream, seeded with 33 on A and 34 on B when selected. The [pulse, bouncing-ball, step, original envelope, LFO and Number Station modes](src/instruments/peaks/README.md) have separate controls for each channel. |
| [Tides](src/instruments/tides) | Variable-slope envelope or oscillator. Select the original 48 kHz two-pole filter and wavefolder for separate unipolar and bipolar curves. Both output stages use the same shaped ramp and gates. The original stage uses full fold drive below MIDI note 0 and pitch-dependent attenuation above it. |
| [Tides 2018](src/instruments/tides2) | Four related outputs with variable phase, ratio or amplitude. Original control ratios lock four ramps to the internal master cycle and change at each lane’s repeat period. Original audio ratios retune independently. Shift selects one of 21 groups in either bank, with unison at the center. The existing slope and shape controls turn these ramps into unipolar signals. |
| [Yarns](src/instruments/yarns) | Four allocated note/gate pairs. Each lane defaults to pitch CV. Select saw, 25% pulse, square, triangle or sine with `mode_a` through `mode_d`. Gated variants output silence and hold phase while the gate is low. The audio oscillators capture pitch and gate every 64 samples at 48 kHz. Bend and glide apply to both pitch CV and audio. Reference sets the CV zero point. The host supplies MIDI notes and voice allocation. |
| [Streams](src/instruments/streams) | Two independent [Streams compressor channels](src/instruments/streams/README.md) with hard/soft knee, automatic sidechain, makeup and limiting. Also includes the original VCA, follower and generic compressor patch modes. |
| [Warps](src/instruments/warps) | Six oversampled cross-modulation algorithms, ten-band graph and original twenty-band vocoders, and a [frequency shifter](src/instruments/warps/README.md#frequency-shifter) with three internal carrier shapes, external carrier, sideband blend and feedback. |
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
