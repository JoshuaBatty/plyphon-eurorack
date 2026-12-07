# Warps cross-modulation

Patch the carrier and modulator to separate input buses. Output 1 carries
the processed signal. Output 2 carries the selected carrier. The existing
`algorithm` control selects the original five graph modes, including the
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

The port covers the cross-modulation stage. The patch supplies the
existing sine and saw carriers and its own vocoder. The hardware input
amplifiers, internal oscillator modulation, frequency shifter and vocoder
engines are outside this stage.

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
