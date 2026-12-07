# Elements strike exciters

Select **Mallet**, **Plectrum** or **Particles** with `strike_model`, then patch a gate to
`input_gate`. Each rising edge excites the existing stereo modal body.
The default **Noise strike** keeps the original patch.

| Control | Mallet | Plectrum |
| --- | --- | --- |
| Strike shape | At zero, releasing the gate progressively shortens the body's decay. At one the mallet leaves the body ringing. | Lengthens the contact before release, from about 2 to 130 ms on a quadratic curve. A new gate restarts the contact. |
| Strike timbre | Sets the low-pass filter and matching pulse amplitude. | Applies the same filter to the negative contact pulse and positive release pulse. |
| Strike signature | The mallet has one positive pulse. | Sets the initial pulse from 5% to 25% of the release pulse. |

**Particles** (`strike_model=3`) produces repeated impacts while the gate
stays high. Each rising edge starts a fresh burst. `strike_shape` sets the
energy lost on each impact, from fast decay at zero to sustained rattling
at one. `strike_timbre` controls the same pulse and filter as the mallet.
Particles leave the body ringing freely. Signature applies to the plectrum.
Each synth owns the original random sequence seeded at `0x21` and advances
it across bursts. Impact times follow the 32 kHz clock, rounded up to the
next host sample with fractional time carried across impacts.

The `strike` control raises the exciter drive up to 0.8. Above 0.8 it
also mixes the direct strike into both pickups. The resonator follows
the mallet's release damping or the plectrum's contact damping on a
2 kHz control clock. Short gates can start a strike at any host frame.
Filter cutoff, impulse area and plectrum timing scale with the sample rate.

The default **Patch** voice uses unity accent and mixes its own noise,
friction, breath and reverb with these strike exciters.

## Reproduce the reference

The mallet/plectrum fixture contains the original exciter's audio and damping at 40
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

To reproduce the particle fixture, substitute `elements_particles` for
`elements_strike` in the commands above. Its driver runs the original raw
and filtered kernels on identical seeded gates, with shape 0.65 and 1.
Each row records the shape, impact frame, raw impulse and filtered samples
at offsets 0, 3 and 11. The patch tests compare both the filtered strikes
and the timing of held and retriggered notes.

## Modal body and space

Select **Elements** on the Voice control to use 52 modal filters and eight
bowed waveguides. Geometry, Brightness, Damping and Position tune these
filters. The side pickup moves at 0.5 Hz. Space fades from a raw exciter
output into stereo spread, then adds a modulated reverb above 0.6. At
1.75 or higher the reverb holds its current tail. The body runs at 32 kHz.

The **Elements** voice uses the original flow bow, granular air source,
reed tube, four-stage diffuser and strike filters. `bow_timbre` sets
the friction cutoff. `blow_shape` selects the air grain restart point
and `blow_timbre` sets playback speed. Raising Blow above two thirds
brings in the reed. Patch a separate signal to `input_blow` for the
diffused, enveloped air input. `input_external` goes straight to the
strike mix. `envelope_shape` moves from short bursts through variable
sustain to sustained notes. `strength` sets exciter accent, with unity at
0.5. Each synth owns its random sequence. The native voice scans sources
in 16-sample batches and retains shorter host gate pulses.

In this voice, **Noise strike** supplies continuous filtered noise.
**Sampled strike** selects the Elements voice automatically. Strike Shape
crossfades nine recordings, Strike Timbre transposes them and each new gate
restarts playback. Strike Signature also sets the air sample offset.
The reference drivers `elements_body.cc` and `elements_sources.cc`
render the compiled original modal voice, including both external inputs,
the individual exciters, repeated gates and a combined stereo patch.

Select **String** for a single dispersive string. Geometry moves from a
curved bridge to a stiff string. **Sympathetic strings** excites five
strings with the same sources. Geometry selects one of eleven chord
voicings. Position moves the second pickup on both string models.

## Ominous FM

**Ominous FM** uses two FM oscillator pairs. Blow and Strike set their
levels. Blow Shape and Strike Shape select frequency ratios. Blow Timbre
and Strike Timbre set modulation depth. Patch audio into `input_blow` and
`input_external` to modulate the first and second oscillators. Bow detunes
the second oscillator. Bow Timbre sets feedback, and Strike Signature
changes how feedback interacts with depth.

Geometry moves between low-pass, high-pass and band-pass filtering.
Brightness sets cutoff. Damping controls the effect of the gate envelope
on both cutoff and volume. Position moves the stereo pickups. Space
blends in the raw oscillator mix or the shared reverb.

The reference drivers `elements_strings.cc`, `elements_ominous.cc` and
`elements_switch.cc` use the source files listed in `elements_body.cc`.
They compare stereo pickups for each voice and for a running patch
that changes voice, pitch, geometry and brightness.
