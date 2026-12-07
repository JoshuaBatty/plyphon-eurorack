# Streams

Route the two program signals to `input_a` and `input_b`. Each channel
has its own excitation bus and output. Choose `mode`, `shape` and `amount`
for channel A. Channel B follows those settings until you set `mode_b`,
`shape_b` or `amount_b` to a value other than −1.

## Excitation processors

For a plucked sound, feed an oscillator to `input_a` and a positive pulse
to `input_excite_a`. Set `mode` to 8, `shape` to 0.25 and `amount` to 0.5.
The program audio picks up the attack and darker tail of the pluck.
Select Gain or Cutoff with `monitor` to route the control signal to another
instrument on the same two output buses.

| Mode | Shape | Amount and excitation |
| --- | --- | --- |
| 5 Attack / decay | Selects attack and decay together. | A rising gate starts a linear attack and exponential decay. Gate strength changes the envelope rate and curve. Amount sets the filter sweep. |
| 6 Attack / release | Selects attack and release together. | A held gate sustains the peak. After the attack, a low gate allows a linear release. Amount sets the filter sweep. |
| 7 Vactrol | Selects the attack and decay of the simulated optical cell. | Positive excitation drives a gradual response. Prior excitation changes its sensitivity. Amount controls the filter sweep and resting cutoff. |
| 8 Plucked vactrol | Selects the attack and decay of the pluck. | A rising gate excites separate amplitude and filter decays. Amount controls the filter sweep and resting cutoff. |
| 9 Filter controller | Sets the cutoff. | Excitation modulates cutoff. Below the Amount midpoint the polarity is inverted. At the midpoint the cutoff follows Shape alone. |
| 10 Lorenz | Sets the speed of the chaotic oscillator. | Excitation adds to the speed. The first half of Amount increases gain modulation. The second half removes cutoff modulation. Channel A uses Z for gain and X for cutoff. Channel B swaps them. |

For modes 5 through 8, Amount increases the filter sweep up to its
midpoint. Above the midpoint it raises the resting cutoff and reduces
the sweep. With `link_times=1` the A Shape knob sets attack and the B
Shape knob sets decay or release for both channels, as in the original
linked envelope and vactrol configurations. Each lane keeps its own
Amount and excitation. Set `mode_b=-1` to select one mode for both.

The integer processors run at 31,089 Hz. Gain and cutoff hold their
values between ticks. A gate opens above 13,653 and rearms below 6,826
on a signed 16-bit input, about 0.417 and 0.208 in host units. The gate
detector checks every host sample, so a one-sample pulse can trigger the
next processor tick. Several edges within one tick produce one trigger.
The continuous vactrol also catches short pulses above the rising
threshold. Filter and Lorenz modulation sample the excitation on each tick.

The Gain monitor divides the original unsigned gain code by 32,767.
Cutoff divides the corresponding frequency code by 65,535.
Audio feeds the program through a two-pole Butterworth low-pass, then
multiplies by Gain. The cutoff spans 20 Hz to 20 kHz exponentially,
limited to 45% of the host sample rate. In filter-controller mode the
firmware emits zero gain modulation. Audio uses unity gain for that mode,
so the filter can pass a signal by itself. This software model assumes a
linear VCA and ideal filter components. The hardware's external level
control, DAC calibration and analog saturation are outside the model.

## Compressors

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

The two native compressor modes use the unlinked hardware control layout. The patch's
attack, release and ratio settings still control its generic compressor.
The linked four-knob compressor configuration is outside these two modes.

The Rust detector computes the original integer gain code on its 31,089 Hz
clock. Each tick samples the most recent host input. The VCA holds that
gain between ticks while the audio runs at the host rate. Below the
detector rate, several ticks can use the same input sample. The audio gain
models an ideal exponential VCA with unity at code 32,767 and 1.55 dB per
256 codes. The hardware gain calibration, filter and analog saturation
are outside this model.

## Reproduce the references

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

The excitation reference uses the same checkout. It covers 42 stereo patches
with independent and linked settings. For each channel it records the original
gain and cutoff codes at 16 positions in an 8,192-tick excitation sequence.
The Rust test checks the corresponding outputs of the shipped graph.

```sh
c++ -std=c++14 -DTEST -fwrapv -O2 -I"$upstream" tests/reference/streams_processors.cc \
  "$upstream/streams/envelope.cc" "$upstream/streams/vactrol.cc" \
  "$upstream/streams/lorenz_generator.cc" "$upstream/streams/resources.cc" \
  -o target/streams-processors
target/streams-processors > target/streams_processors.txt
diff -u tests/reference/streams_processors.txt target/streams_processors.txt
```
