# Elements strike exciters

Select **Mallet** or **Plectrum** with `strike_model`, then patch a gate to
`input_gate`. Each rising edge excites the existing stereo modal body.
The default **Noise strike** keeps the original patch.

| Control | Mallet | Plectrum |
| --- | --- | --- |
| Strike shape | At zero, releasing the gate progressively shortens the body's decay. At one the mallet leaves the body ringing. | Lengthens the contact before release, from about 2 to 130 ms on a quadratic curve. A new gate restarts the contact. |
| Strike timbre | Sets the low-pass filter and matching pulse amplitude. | Applies the same filter to the negative contact pulse and positive release pulse. |
| Strike signature | The mallet has one positive pulse. | Sets the initial pulse from 5% to 25% of the release pulse. |

The `strike` control raises the exciter drive up to 0.8. Above 0.8 it
also mixes the direct strike into both pickups. The resonator follows
the mallet's release damping or the plectrum's contact damping on a
2 kHz control clock. Short gates can start a strike at any host frame.
Filter cutoff, impulse area and plectrum timing scale with the sample rate.

These two models implement the synthesized strike exciters with unity
accent. The sample-player and particle strike models, hardware accent
input, and factory body and space processing are outside this port.
Bow, blow, noise strike, external audio and reverb retain the host patch's
signal paths.

## Reproduce the reference

The fixture contains the original exciter's audio and damping at 40
points in four patches. It includes timbre endpoints and a second pick
strike before the first pick releases. The patch test isolates the direct
sound by subtracting the public stereo output at two strike levels with
the same resonator drive.

Use an eurorack checkout at `f4cfa7697095a28d292bff758beb51deb49b5a86`
with its stmlib submodule. Run from the crate directory.

```sh
upstream=/path/to/eurorack
mkdir -p target
c++ -std=c++14 -DTEST -include cstring -O2 -ffp-contract=off -I"$upstream" \
  tests/reference/elements_strike.cc "$upstream/elements/dsp/exciter.cc" \
  "$upstream/elements/resources.cc" "$upstream/stmlib/dsp/units.cc" \
  "$upstream/stmlib/utils/random.cc" -o target/elements-reference
target/elements-reference > target/elements_strike.txt
diff -u tests/reference/elements_strike.txt target/elements_strike.txt
```
