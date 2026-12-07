# Warps

Patch the carrier and modulator to separate input buses. Output 1 carries
the processed signal. With `shift_mode` at 0, output 2 carries the selected
carrier. The `algorithm` control selects the original five graph modes, including the
ten-band vocoder, while `crossmod` has its default value of âˆ’1.

Set `crossmod` to any position from 0 to 5 to use the native processor.
Fractional values blend adjacent rows. For example, 2.5 mixes equal parts
diode and digital ring modulation.

| Position | Sound | Timbre control |
| --- | --- | --- |
| 0 | Crossfade | Moves from carrier to modulator along an equal-power curve. |
| 1 | Wavefolder | Changes how far the summed and multiplied inputs travel through the folding curve. |
| 2 | Diode ring modulation | Drives the diode pair into the soft limiter. |
| 3 | Digital ring modulation | Increases the gain of the product before soft saturation. |
| 4 | XOR | Blends the summed inputs with their signed 16-bit XOR. |
| 5 | Comparator | Sweeps from the lower input through threshold selection and magnitude comparison to a signed magnitude output. |

The Rust unit runs the algorithms at six times the host sample rate with
the original symmetric 48-tap input and output filters. Inputs use the
normalized audio range of âˆ’1 to +1. The measured folding curve uses
signed 16-bit samples. Each synth owns its filter history. The algorithm
position and timbre follow the host control blocks.

Set `vocoder_release` to 0â€“1 for the original twenty-band filter bank.
Raise it to slow the envelope decay and turn it fully up to hold the
current envelopes. `timbre` shifts the formants around its midpoint.
The carrier can come from the input bus or the patch's sine or saw. The
native filters run at 8, 32 and 96 kHz. A 60-sample block at 96 kHz adds
0.625 ms to the vocoded output. The host holds each input sample between
clocks and averages native output over the host sample. Output 2 carries
the carrier directly. Frequency shifting takes precedence when enabled.
The patch supplies normalized inputs to the filter bank.

## Panel morph

Set `panel_algorithm` to 0–8 to select the original two-output modulator.
Positions 0 through 5 follow the table above. Above 5 the comparator fades
toward the raw modulator. The transition around 5.6 leads into the
twenty-band vocoder. From 6 to 8 the control lengthens the release and
finally freezes the envelopes. Timbre controls the cross-modulation
parameter or shifts the vocoder formants.

With `carrier_shape=0`, the two drive controls set each input's VCA and
saturation. The second output carries the gated, drive-scaled input sum.
Shapes 1–3 use the internal carrier at `frequency` Hz. They change from
sine, triangle and saw to saw, pulse and filtered noise as the algorithm
enters the vocoder range. The carrier input modulates the oscillator and the
second output carries its waveform. The modulator drive remains active.

Both outputs use the original clipping and 16-bit conversion. The signal
path runs in groups of 60 samples at 96 kHz, adding 0.625 ms of latency.
The patch holds inputs between native ticks and averages the outputs over
each host sample.

## Frequency shifter

Set `shift_mode` to 1 (sine), 2 (harmonics) or 3 (buzzy). These carriers
shift the sum of the two input buses. The `shift` control sets the signed
rate, with zero at 0.5. Fine adjustment around the center gives way to
an exponential range. The bipolar `shift_cv` adds to the knob near the
center and transposes the rate toward the ends.

Set `shift_mode` to 4 for an external carrier on `input_carrier` and a
signal on `input_modulator`. Here `shift` plus `shift_cv` rotates the
carrier phase over one turn. With either carrier source, `timbre` blends
the upper and lower sidebands in opposite directions on the two outputs.
For example, a 1,024 Hz input with mode 1, `shift=0.9` and `timbre=1`
gives 1,280 Hz on output 1 and 768 Hz on output 2. `shift_feedback`
feeds the filtered main signal back into the soft limiter. `shift_mix`
sets both outputs from dry (0) to wet (1).

At the original 96 kHz rate the unit uses the 17 original all-pass poles.
At other host rates it maps the poles and feedback filter to that rate.
Control changes ramp over 0.625 ms, rounded to the nearest host frame.
The two complex waveforms use 16-bit tables. Sine and phase rotation
use trigonometric functions.

## Reproduce the reference

The panel fixture captures both original outputs while switching among
ten patches, including the carrier crossfade and the middle of the
vocoder transition. The patch compares 650 stereo frames with a tolerance
of three signed 16-bit counts.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstring -I"$upstream" \
  tests/reference/warps_panel.cc "$upstream"/warps/dsp/{modulator,oscillator,vocoder,filter_bank}.cc \
  "$upstream/warps/resources.cc" "$upstream/stmlib/dsp/units.cc" "$upstream/stmlib/utils/random.cc" \
  -o target/warps-panel
target/warps-panel > target/warps_panel.txt
diff -u tests/reference/warps_panel.txt target/warps_panel.txt
```

The twenty-band fixture drives `Vocoder::Process` with a stepped modulator
and a periodic carrier. Four patches check formants, release and envelope
freeze. Compile against the same pinned checkout used below.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstring -I"$upstream" \
  tests/reference/warps_vocoder.cc "$upstream/warps/dsp/vocoder.cc" \
  "$upstream/warps/dsp/filter_bank.cc" "$upstream/warps/resources.cc" \
  "$upstream/stmlib/dsp/units.cc" -o target/warps-vocoder
target/warps-vocoder > target/warps_vocoder.txt
diff -u tests/reference/warps_vocoder.txt target/warps_vocoder.txt
```

The fixture contains 396 outputs from the original processor. Its driver
feeds two stepped bipolar signals through the original sixfold converters
and cross-modulation functions in 60-frame blocks at fixed control values.
Each row starts with position and timbre, followed by twelve samples. The
normal Cargo tests compare these with the registered Plyphon patch, using
an absolute tolerance of 0.00004.

Use a C++14 compiler on Linux with an eurorack checkout at
`f4cfa7697095a28d292bff758beb51deb49b5a86` and its pinned stmlib
submodule. From the crate directory run the following commands.

```sh
upstream=/path/to/eurorack
mkdir -p target
c++ -std=c++14 -DTEST -O2 -ffp-contract=off -ffunction-sections \
  -fdata-sections -Wl,--gc-sections -I"$upstream" \
  tests/reference/warps_crossmod.cc "$upstream/warps/resources.cc" \
  -o target/warps-crossmod-reference
target/warps-crossmod-reference > target/warps_crossmod.txt
diff -u tests/reference/warps_crossmod.txt target/warps_crossmod.txt
```

The shifter fixture checks both 16-bit outputs at 20 frames in each of six
patches, including startup, feedback, both shift directions and an external
carrier. The patch tests allow one 16-bit count of difference at 96 kHz.
Build its driver against the same checkout.

```sh
c++ -std=c++14 -DTEST -include cstring -O2 -ffp-contract=off -I"$upstream" \
  tests/reference/warps_shifter.cc "$upstream/warps/dsp/modulator.cc" \
  "$upstream/warps/dsp/oscillator.cc" "$upstream/warps/dsp/vocoder.cc" \
  "$upstream/warps/dsp/filter_bank.cc" "$upstream/warps/resources.cc" \
  "$upstream/stmlib/dsp/units.cc" "$upstream/stmlib/utils/random.cc" \
  -o target/warps-shifter-reference
target/warps-shifter-reference > target/warps_shifter.txt
diff -u tests/reference/warps_shifter.txt target/warps_shifter.txt
```
