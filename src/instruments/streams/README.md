# Streams compressor

Select **Streams hard knee** or **Streams soft knee** with `mode`.
Each channel measures its own program input. Patch a signal into the
corresponding `input_excite_a` or `input_excite_b` bus to duck the program.
A sidechain sample at or above 1/32 full scale activates it immediately.
A separate detector with about five seconds of energy decay keeps it active
between peaks. As that detector falls below threshold, metering returns
to the program input.

| Control | Response |
| --- | --- |
| Threshold | The normalized panel range spans roughly −30 to 0 dBFS in steps of 0.12 dB. |
| Amount, 0 to 0.5 | Moves from about 25:1 compression to unity ratio, without makeup gain. |
| Amount, 0.5 to 1 | Adds makeup gain and adjusts the ratio. When the compensated threshold approaches full scale, the limiter uses an instantaneous attack. |
| Hard knee | Uses 0.2 ms attack and 151 ms release. |
| Soft knee | Uses a curved knee with 2.05 ms attack and 69.8 ms release. |

The two native modes use the unlinked hardware control layout. The patch's
attack, release and ratio settings still control its generic compressor.
The linked four-knob configuration is outside the native modes.

The Rust detector computes the original integer gain code on its 31,089 Hz
clock. Each tick samples the most recent host input. The VCA holds that
gain between ticks while the audio runs at the host rate. Below the
detector rate, several ticks can use the same input sample. The audio gain
models an ideal exponential VCA with unity at code 32,767 and 1.55 dB per
256 codes. The hardware gain calibration, filter and analog saturation
are outside this model.

## Reproduce the gain reference

The driver runs two instances of the original compressor on program
transients and separate sidechain pulses. Seven patches exercise the two
knees, makeup, limiting and unity ratio. Each row begins with mode and
the two 16-bit knob positions, followed by 24 stereo gain-code pairs.
The patch test recovers those codes from the rendered audio levels.

Use a C++14 compiler and an eurorack checkout at
`f4cfa7697095a28d292bff758beb51deb49b5a86` with its stmlib submodule.

```sh
upstream=/path/to/eurorack
mkdir -p target
c++ -std=c++14 -DTEST -O2 -I"$upstream" tests/reference/streams_compressor.cc \
  "$upstream/streams/compressor.cc" "$upstream/streams/resources.cc" -o target/streams-reference
target/streams-reference > target/streams_compressor.txt
diff -u tests/reference/streams_compressor.txt target/streams_compressor.txt
```
