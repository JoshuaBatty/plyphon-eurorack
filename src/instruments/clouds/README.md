# Clouds looping delay

Set `playback` to **Looping delay** to use the stereo recording as a delay.
Both playback modes share the same two seconds of tape. You can record in
granular mode, freeze it, then change modes to loop the same sound.

| Control | Recording | Frozen |
| --- | --- | --- |
| Position | Sets delay time from two samples to nearly two seconds. The read head glides to the new time. | Selects the section of tape to loop. |
| Size | Used by the granular mode. | The numeric range 0–1 sets loop duration on a cubic curve, from about 20 ms to two seconds. |
| Pitch | The live delay plays at its recorded pitch. | Transposes an untapped loop by up to three octaves in either direction. |
| Trigger | Sets delay time from the interval between rising edges. | Restarts the loop. Taps set its duration and lock playback to recorded pitch. |
| Freeze | Stops the write head and starts loop playback. | Release to resume recording and follow the live delay head. |

A tap interval must exceed 4 ms and fit on the tape. Tap timing expires
after nearly two seconds without another edge. Position and size edits
take effect at the next frozen loop boundary. A short crossfade joins
the old and new read positions. Feedback, reverb and dry/wet mix use
the patch's existing stereo routing.

The delay ports the Clouds looping sample reader, including its four-point
Hermite interpolation and twelve-bit fractional addresses. The splice time
and delay glide scale with the host sample rate. The tape stores host
floating-point samples and recording resumes directly on unfreeze.
Density, texture and spread shape the granular mode. The hardware
diffuser, live pitch shifter, tone filters, low-resolution recording,
time-stretch and spectral engines are outside this delay path.

## Reproduce the reference

The reference driver configures the original looping sample player with a
two-second stereo buffer at 32 kHz. It records past the end of the buffer,
freezes and transposes the loop first by +12 and then by −5.1234 semitones,
taps a new period, and resumes recording.
The input fits 16-bit PCM exactly. Each output row contains a frame
number and two channel samples. The patch test compares them with an
absolute tolerance of 0.00001.

From the crate directory, use a C++14 compiler and the eurorack checkout
at `f4cfa7697095a28d292bff758beb51deb49b5a86` with its pinned stmlib
submodule.

```sh
upstream=/path/to/eurorack
mkdir -p target
c++ -std=c++14 -DTEST -O2 -ffp-contract=off -I"$upstream" \
  tests/reference/clouds_loop.cc "$upstream/stmlib/dsp/units.cc" \
  -o target/clouds-reference
target/clouds-reference > target/clouds_loop.txt
diff -u tests/reference/clouds_loop.txt target/clouds_loop.txt
```
