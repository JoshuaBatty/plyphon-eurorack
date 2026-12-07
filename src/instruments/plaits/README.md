# Plaits

Select a voice with `model` and set its pitch with `frequency` in Hz. The two output
channels carry OUT and AUX. Most voices use `harmonics` to select a sound family
and `timbre` and `morph` to change its tone.

| Model | Voice | Controls and outputs |
| --- | --- | --- |
| 0 | Two-operator FM | Harmonics selects the frequency ratio, Timbre sets the modulation index, and Morph controls feedback. AUX carries the sub-oscillator. |
| 1 | Harmonic oscillator | OUT mixes 24 additive partials. AUX plays an eight-drawbar organ. |
| 2 | Waveshaping | Morph skews a triangle, Harmonics blends five transfer curves and Timbre drives two wavefolders. AUX blends a sine with the second folder. |
| 3 | Filtered noise | Timbre sets the clock and Morph sets resonance. Harmonics sweeps the main filter and sets the distance between the two AUX bandpasses. Trigger syncs the noise clocks and extends their low range. |
| 4 | Wavetable | Timbre and Morph scan the rows and columns of 192 factory waves. Harmonics selects the bank and changes the scan from continuous to stepped. AUX quantizes OUT in 1/32 steps. |
| 5 | Granular formant | Two synchronized formant oscillators feed OUT. AUX carries the variable-filter simulation. |
| 6 | Virtual analog | OUT mixes a pulse and saw. AUX carries a pair of hard-synced oscillators. |
| 7 | Bass drum | Analog bass drum on OUT and a synthetic bass drum on AUX. |
| 8 | Snare drum | Analog snare on OUT and a synthetic snare on AUX. |
| 9 | Hi-hat | Six square oscillators on OUT and a ring-modulated metallic source on AUX. |
| 10 | Chord | Harmonics selects one of eleven chords. Timbre changes its inversion and Morph blends drawbars and wavetables. AUX carries the root. |
| 11 | Swarm | Eight grains spread in pitch, with saws on OUT and sines on AUX. |
| 12 | Modal resonator | The exciter drives 24 resonances. AUX carries the exciter. |
| 13 | String resonator | Strikes rotate across three strings. Harmonics controls the curved bridge and dispersion. AUX carries the exciter. |
| 14 | Particles | Six impulse trains excite resonant filters. Harmonics spreads their pitches, Timbre sets their density and Morph moves from a diffuse tail to narrow resonances. AUX carries the impulses. |
| 15 | Speech | Harmonics blends formant, SAM and LPC voices and selects five word banks. Morph scans phonemes or words. Timbre shifts the formants. AUX carries the vocal excitation. |
| 16 | Virtual analog VCF | Morph mixes a variable oscillator and sub-oscillator. Timbre sets filter cutoff, and Harmonics controls resonance and filter slope. AUX carries the high-pass output. |
| 17 | Phase distortion | Harmonics selects the modulator ratio, Timbre sets its depth and Morph its symmetry. OUT synchronizes the modulator. AUX lets it run freely. |
| 18–20 | Six-operator FM | Each model holds 32 patches. Harmonics selects the patch, and Timbre adjusts the modulator levels. Morph scans the envelopes in Open mode and changes their speed in Trigger mode. Triggered notes alternate between two voices. |
| 21 | Wave terrain | Harmonics scans eight surfaces. Timbre sets the radius of the orbit and Morph shifts its centre. |
| 22 | String machine | Harmonics selects the chord, Morph changes the drawbar registration and Timbre controls the filters and stereo ensemble. |
| 23 | Chiptune | OUT carries hard-synced square chords and AUX a stepped triangle bass. In Trigger mode Timbre selects the arpeggiator direction and octave range. |

## Trigger, level and modulation

The low-pass gate (LPG) starts in **Open** mode. Route an input bus to `input_lpg` and
select **Trigger** to play notes with a pulse. Select **Level CV** to control the level
with a 0–1 signal. To supply both note events and velocity, select **Trigger**,
route gate pulses to `input_lpg`, and send a 0–1 velocity signal to `input_level`.
The engine reads this level on its synthesis clock. Hold it across each delayed
trigger, or vary it continuously for voices that use the LPG. A patched
`input_level` drives the LPG in Open mode as well. Its default bus is −1.
For voices that use the LPG, `decay` sets the release time and
`lpg_colour` opens the filter. The drum and physical models use their own envelopes.

In Trigger mode, `pitch_modulation`, `timbre_modulation` and `morph_modulation`
apply the internal decay envelope with a signed depth from −1 to +1. They default
to zero. Pitch modulation spans up to four octaves. A word trigger uses the pitch
and morph depths for speech intonation and playback speed. A nonzero
`speech_prosody` or `speech_speed` overrides the corresponding depth. Chiptune uses
`timbre_modulation` for its own decay envelope. Negative depth affects OUT, and a
positive depth also applies the envelope to the bass.

Route an audio bus to `input_pitch`, `input_timbre` or `input_morph` to replace
that destination's internal envelope. Each bus starts disconnected at -1. Pitch
input is measured in semitones. Timbre and Morph accept signed offsets in their
0–1 parameter range. The three depth controls scale their respective inputs
in Open, Trigger and Level CV modes. The voice samples each bus at the start
of each twelve-sample synthesis block. Patching the pitch or morph input also
releases its speech assignment. Patching timbre disables the chiptune envelope.

## Sound data from a host buffer

Set `resource_buffer` to the number of a mono buffer with exactly 4,096 frames.
Store one byte per frame as a floating-point integer from 0 to 255. Use −1 for the
factory sounds. Each voice copies its own data when the buffer number, model or
`resource_revision` changes. Increment the revision after editing an existing
buffer or after a previously missing buffer becomes available. Missing buffers,
invalid dimensions, fractional bytes and out-of-range values select the factory data.

| Model | Bytes |
| --- | --- |
| Wavetable (4) | Bytes 0–63 map the fourth bank’s 8 × 8 grid. Selectors 0–191 select factory waves and 192–206 select up to 15 custom waves. Custom waves start at byte 64. Each has 132 little-endian signed 16-bit samples of integrated wave data, including four wrap samples. |
| Six-operator FM (18–20) | 32 packed DX7 voices of 128 bytes each, without a SysEx header or checksum. The buffer replaces the selected model’s factory bank. |
| Wave terrain (21) | A 64 × 64 height map in row-major order. The engine interprets each byte as a signed value from −128 to 127. The custom surface follows the eight factory surfaces. |

The payload goes directly to the selected engine. For example, fill a buffer with
the 4,096 bytes of a packed FM bank, load it with the host’s buffer API, then
select model 18 and set `resource_buffer` to its number.
