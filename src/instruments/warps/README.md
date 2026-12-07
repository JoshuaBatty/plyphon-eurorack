# Warps

Patch the carrier and modulator to separate input buses. Output 1 carries
the processed signal. With `shift_mode` at 0, output 2 carries the selected
carrier. The `algorithm` control selects the original five graph modes, including the
ten-band vocoder, while `crossmod` has its default value of −1.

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
normalized audio range of −1 to +1. The measured folding curve uses
signed 16-bit samples. Each synth owns its filter history. The algorithm
position and timbre follow the host control blocks.

The cross-modulation patch supplies sine and saw carriers and a ten-band
vocoder. Hardware input amplifiers, the original cross-modulation
oscillator and the original vocoder are outside this port.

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
