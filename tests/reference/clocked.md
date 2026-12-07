# Reproduce the clock and gate hashes

The two drivers print the firmware hashes used by `tests/it/clocked.rs`.
Use a C++14 compiler and an eurorack checkout at
`f4cfa7697095a28d292bff758beb51deb49b5a86` with its `avrlib` and `stmlib`
submodules initialized. Run these commands from the crate directory.

```sh
upstream=/path/to/eurorack
mkdir -p target
c++ -std=c++14 -O2 -Itests/reference/grids_host -I"$upstream" \
  tests/reference/grids_clock.cc "$upstream/grids/pattern_generator.cc" \
  "$upstream/grids/resources.cc" "$upstream/avrlib/random.cc" \
  -o target/grids-reference
./target/grids-reference

c++ -std=c++14 -DTEST -O2 -ffp-contract=off -I"$upstream" \
  tests/reference/marbles_clock.cc "$upstream/marbles/random/t_generator.cc" \
  "$upstream/marbles/ramp/ramp_extractor.cc" "$upstream/marbles/resources.cc" \
  "$upstream/stmlib/dsp/units.cc" -o target/marbles-reference
./target/marbles-reference
```

Grids prints the algorithm (0 for drums, 1 for Euclidean), clock-output
setting, ticks per input edge and hash. Each hash covers all six output bits
at 256 edges. The `grids_host` headers supply desktop memory access, EEPROM
stubs, LED constants and the three integer operations used by the core.

Marbles prints the clock source (0 for internal, 1 for external), model
number (1 through 7 in bank order) and hash. Each hash covers T1, T2 and
T3 at 65,536 consecutive samples. The driver uses the firmware's fallback
random generator for a repeatable seed. Both drivers print rows in the same
order as the Rust test arrays. Cargo tests use those arrays directly.

## Marbles X/Y

Run the following command with a C++14 compiler on PATH, or set `CXX`
to the compiler executable. The driver extracts the six factory scale
initializers from the pinned checkout and builds the original T and X/Y
processors without the hardware settings or board drivers.

```sh
python tests/reference/marbles_xy.py /path/to/eurorack > tests/reference/marbles_xy.txt
```

Each row gives the scenario, frame and four pitch offsets in semitones
at 32 kHz. The eight scenarios cover all five clock sources, all three
control modes, the six scales, register shifts, locking, random jumps,
glide, external reset and Y division. The reference uses separate seeded
T and X/Y streams and installs each scale on all four lanes, as the
hosted patch does. Audio bus connections bypass the board clock jack's
settling period.

Pass `--learning` to the same driver to reproduce
`tests/reference/marbles_learn.txt`. The original ScaleRecorder receives
nine notes, including repeated notes across octave boundaries. Its
Quantizer then plays six probe pitches at three selection levels.
