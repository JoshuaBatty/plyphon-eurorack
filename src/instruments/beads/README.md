# Beads wavetable grains

Set `source=2` and pulse `input_seed`, or raise `density` for automatic
grains. `wave_bank` selects one of twelve banks, A–L. `time` scans its
sixteen waves. Each new grain captures the bank, wave, pitch, shape, size
and bit depth. The root is 130.81 Hz. `wave_quality` selects 4, 6, 7 or
16 bits, with 16 as the default. Freeze blocks new wavetable grains and
holds active envelopes while their oscillators continue. Factory waves
always play forward.

The 32 shared grain slots use the patch's seed timing, duration in seconds
and scatter for position and pan. Each wavetable grain sets its level
from the overlap count when it starts. A full bank of active grains skips
new seeds. The continuous dry wavetable oscillator and the hardware's
voice-stealing scheduler are outside this port.

## Reproduce the reference

The fixture compares two overlapping grains with control changes during
freeze. Its C++ driver runs the original grain over the original samples.
One zero-filled guard wave makes the original reader's zero-weight neighbor
valid at the final endpoint. Set `upstream` to the eurorack checkout at
`f4cfa7697095a28d292bff758beb51deb49b5a86` with its pinned stmlib submodule.

```sh
mkdir -p target
c++ -std=c++14 -DTEST -O2 -ffp-contract=off -I"$upstream" \
  tests/reference/beads_wavetable.cc "$upstream/beads/resources.cc" \
  "$upstream/stmlib/dsp/units.cc" -o target/beads-waves
target/beads-waves > target/beads_wavetable.txt
diff -u tests/reference/beads_wavetable.txt target/beads_wavetable.txt
```
