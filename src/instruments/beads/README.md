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
new seeds.

Set `source=3` for the continuous factory oscillator and grain mix. Turn
`mix` from the dry oscillator to the seeded grain layer. Both pass through
Beads' two limiters and modulated stereo reverb. The oscillator scans the
chosen bank with `time`, fades for 25 ms on bank changes, and uses 4, 16,
7 or 16 bits at the four quality settings. `wave_drift` adds a slow
negative or faster positive random walk. Freeze pauses that motion. Pitch
and mix ramp over twelve samples. This stage runs at 48 kHz and holds
samples between clocks, averaging them over each host sample. The existing
grain scheduler and seconds-based size control run at the host rate.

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

The second fixture runs the original factory synth without grain triggers.
It checks all four oscillator resolutions, bank fades, drift and stereo tails.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstdio -include cstring \
  -I"$upstream" tests/reference/beads_synth.cc "$upstream/beads/dsp/synth.cc" \
  "$upstream/beads/dsp/trigger_generator.cc" "$upstream/beads/resources.cc" \
  "$upstream/stmlib/utils/random.cc" "$upstream/stmlib/dsp/units.cc" -o target/beads-synth
target/beads-synth > target/beads_synth.txt
diff -u tests/reference/beads_synth.txt target/beads_synth.txt
```
