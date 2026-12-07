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
grain scheduler runs at the host rate when `seed_mode=0`.

## Recorded grains

With `source=0`, select a recording medium with `record_quality`.
The mono setting mixes both inputs and doubles the recording time.

| Quality | Stereo time | Recording | Output |
| --- | --- | --- | --- |
| 1 · Digital | 4 s | 16-bit at 48 kHz | 48 kHz |
| 2 · Vintage digital | 8 s | 12-bit at 32 kHz | 32 kHz with quantized dry signal |
| 3 · Clean tape | 10.67 s | 12-bit at 24 kHz | 48 kHz with 48-tap sample-rate conversion |
| 4 · Dirty tape | 16 s | Eight-bit mu-law at 24 kHz | 24 kHz with wow, flutter and low-pass filtering |

Size uses the normalized panel curve. The lower third plays grains
backward, and the upper two thirds play forward. Reverse flips the
selected direction. Time sets the read position. Scatter varies position
and pan. Grains keep moving through the stored recording on freeze, and
the recorder crossfades into live audio on release. A change of medium
or channel count starts an empty recording.

The wet mix passes through a 40 Hz feedback high-pass and media-specific
saturation or limiting before reaching the recording head. Reverb follows
the dry/grain mix, with a limiter on each side. A group of twelve samples
adds 0.25–0.5 ms of wet and dry latency in this mode. Seed mode 0 permits
free-running and external seeds. Modes 1–4 use the factory seed clock.

## Clocked multitap delay

With native recording selected, hold size above 0.99 for 1.5 seconds to
enter delay mode. Returning size below 0.98 starts the transition back to
grains. The wet signal fades through each transition as recording continues.

Use rising edges on the seed input to set the clock, or select free-running
with `delay_clock`. Density spans the original ratio knob over its numeric
range 0-80. Time crossfades between adjacent tap multiples. Shape sets
the tap envelopes. On freeze, the same controls select and shape overlapping
slices of the recording. Pitch transposes the taps with two read heads and
a 2,048-sample window. `delay_bandwidth` sweeps the resonant filter from
low-pass through the open center position to high-pass. All four recording
media retain their feedback, reverb and output processing.

## Factory seeds

With `source=3`, select the factory allocator with `seed_mode`. It renders
32 grains at 48 kHz, applies overlap gain and stereo panning, and fades
voices before stealing them. `seed_mono` crossfades one grain into the next.
Freeze holds the grain and stealing envelopes while the waves continue.

| `seed_mode` | `input_seed` behavior |
| --- | --- |
| 0 | Uses the existing patch scheduler. |
| 1 | Each rising edge starts one grain. |
| 2 | A rising edge starts a grain. A held gate repeats at `density` Hz. |
| 3 | A held gate produces randomized intervals at the selected density. |
| 4 | External clock. Below `seed_sync=0.48`, the divider selects 1, 2, 3, 4, 6, 8, 12 or 16. Above 0.52, pulses pass with increasing probability. The middle range skips every pulse. Fast periodic clocks engage the original smoothed audio-rate tracking. |

`size` sets the grain duration in seconds. `scatter` randomizes the wave
selected on each seed and sets its stereo spread. `wave_drift` controls the
continuous oscillator separately. Its random sequence stays independent of
grain activity so edits to seed timing preserve the dry output. Gate edges
between native sample times latch until the next 48 kHz sample. Coincident
random events follow sample order in the patch. The module batches its
trigger and grain draws in groups of twelve.

## Reproduce the reference

The recording fixture compares both outputs of the original processor
under all four media in stereo and mono. It includes reverse and forward
grains, feedback, freeze, thaw, reverb and dirty-tape modulation.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstdio -include cstring -I"$upstream" \
  tests/reference/beads_record.cc "$upstream"/beads/dsp/{processor,delay_clock,delay_controller,trigger_generator,mu_law}.cc \
  "$upstream/beads/resources.cc" "$upstream/stmlib/dsp/units.cc" "$upstream/stmlib/utils/random.cc" \
  -o target/beads-record
target/beads-record 2>target/beads_record.txt
diff -u tests/reference/beads_record.txt target/beads_record.txt
```

Build the delay fixture with the same sources, replacing `beads_record.cc`
with `beads_delay.cc`. It renders clock transitions, pitched taps, feedback
and frozen slices in all four media. The reference is written to stderr.

The seeded-synth fixture uses the original `Synth::Render` with seven
patches. It includes all four seed timings, mono and polyphonic allocation,
freeze, dry/wet mixing, and dense aligned seeds that engage both limiters.
The driver converts duration and train frequency to seconds and Hz.
The original test build prints its voice-stealing diagnostics on stdout.
The stereo fixture is on stderr.

```sh
mkdir -p target
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstdio -include cstring \
  -I"$upstream" tests/reference/beads_allocator.cc "$upstream/beads/dsp/synth.cc" \
  "$upstream/beads/dsp/trigger_generator.cc" "$upstream/beads/resources.cc" \
  "$upstream/stmlib/utils/random.cc" "$upstream/stmlib/dsp/units.cc" -o target/beads-seeds
target/beads-seeds 2>target/beads_allocator.txt
diff -u tests/reference/beads_allocator.txt target/beads_allocator.txt
```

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
