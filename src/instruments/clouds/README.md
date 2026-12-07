# Clouds tape playback

Set `playback` to **Looping delay** to use the stereo recording as a delay.
The three tape modes share two seconds of audio. You can record in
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
Density, texture and spread shape the granular mode. The native tape settings below add the original processing.

## Time stretch

Set `playback=2` to follow a section of the tape with two overlapping
windows. At each splice the player compares the signs of the summed stereo
waveforms to find a matching start point. Both channels use the same splice.
`position` selects the section, from recent audio to older audio. `size`
sets the window length on a normalized scale with targets from 4 to 128 ms.
Pitch changes slew by up to one octave per splice. Freeze holds the recording
while playback continues. A rising `input_trigger` sweeps from the oldest
available position back toward the knob over the trigger interval (10 ms to 10 s).
The existing feedback, reverb and mix controls apply to this mode.

The reader uses the host's floating-point tape and scales window lengths
and correlation spacing from 4 to 192 kHz. Trigger timing uses a 1 ms clock.
Each audio frame captures up to 32 stereo signs or checks eight candidate
offsets of at most 52 words each. A live splice can differ from the
original foreground search as the recording advances during sign capture.

## Spectral textures

Set `playback=3` to capture the stereo input in the frequency domain.
`position` writes and blends two spectral textures per channel. Freeze holds
the stored magnitudes and advances the captured phases. Pitch transposes
the bins, size warps their frequencies and texture quantizes or reshapes their
magnitudes. The numerical density range of 0–80 controls refresh and phase
randomization. A gate on `input_trigger` applies one of four spectral glitches.
Short pulses are latched until the next frame. Feedback passes through a
high-pass filter and soft limiter. Reverb and mix use the patch's stereo routing.

At 32 kHz the processor uses 4,096 samples per transform and advances by
1,024 samples. It stores 16-bit input and overlap-add output samples.
At other rates the patch holds inputs and averages each native output over
the host sample. The spectral memory is independent of the two-second tape.

## Native tape

Select `tape_quality` 1�4 to record 16-bit stereo, 16-bit mono, eight-bit
stereo or eight-bit mono. The 16-bit tape runs at 32 kHz. The eight-bit
tape runs at 16 kHz and uses mu-law compression with 45-tap resampling
filters. Recording times are approximately 1.02, 1.86, 4.09 and 7.42
seconds. A quality change starts an empty recording. Switching between
grain, delay and stretch modes preserves the tape.

In granular mode, density spans the original knob over the numerical
range 0�80. Low values schedule periodic grains, high values schedule
random grains, and the center leaves seeding to the trigger. Size uses
the normalized grain size curve. The upper quarter of texture adds stereo
diffusion. In the delay and stretch modes, density sets diffusion and
texture sweeps the resonant low-pass and high-pass filters. The live and
tap-synchronized loop uses two crossfading pitch heads. Feedback returns
the filtered wet signal before reverb. Freeze captures a short input tail
to crossfade when recording resumes.

The tape processes 32-sample blocks at 32 kHz, adding 1 ms of wet latency.
The patch holds host inputs between native ticks and averages the output
over each host sample. Spectral mode uses its own capture memory.

## Stereo reverb

Set `original_reverb=1` for the Clouds reverb on any playback mode.
Four all-pass diffusers feed two cross-coupled delay paths at 32 kHz.
The delay network uses 12 fractional bits and two modulation oscillators.
Feedback raises the damping cutoff. While frozen, feedback also increases
the reverb amount. Mix remains the final dry/wet control.

## Reproduce the reference

The tape fixture samples the original processor immediately before reverb.
Eight patches cover the four media in grain and delay modes through freeze
and thaw. Run each patch in a fresh process so all delay memory starts at zero.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstring -I"$upstream" \
  tests/reference/clouds_tape.cc "$upstream"/clouds/dsp/{granular_processor,correlator,mu_law}.cc \
  "$upstream"/clouds/dsp/pvoc/*.cc "$upstream/clouds/resources.cc" \
  "$upstream/stmlib/utils/random.cc" "$upstream"/stmlib/dsp/{units,atan}.cc -o target/clouds-tape
for m in 2 0; do for q in 0 1 2 3; do target/clouds-tape "$m" "$q"; done; done > target/clouds_tape.txt
diff -u tests/reference/clouds_tape.txt target/clouds_tape.txt
```

The room fixture drives the original looping player into the stereo reverb,
then samples the tail after both input channels fall silent.

```sh
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstring -I"$upstream" \
  tests/reference/clouds_room.cc "$upstream/stmlib/dsp/units.cc" -o target/clouds-room
target/clouds-room > target/clouds_room.txt
diff -u tests/reference/clouds_room.txt target/clouds_room.txt
```


The spectral fixture renders the upstream stereo phase vocoder through four
patches, then freezes each one after 16,384 samples. It includes a gated
glitch on a transposed texture. The patch uses the original forward transform
and Plyphon's normalized inverse transform. The stereo checkpoints allow
two output quantization steps for numerical differences. Build with the
pinned checkout and stmlib described below.

```sh
mkdir -p target
c++ -std=gnu++14 -DTEST -O2 -ffp-contract=off -include cstring -I"$upstream" \
  tests/reference/clouds_spectral.cc "$upstream"/clouds/dsp/pvoc/*.cc \
  "$upstream/clouds/resources.cc" "$upstream/stmlib/utils/random.cc" \
  "$upstream/stmlib/dsp/units.cc" "$upstream/stmlib/dsp/atan.cc" -o target/clouds-spectral
target/clouds-spectral > target/clouds_spectral.txt
diff -u tests/reference/clouds_spectral.txt target/clouds_spectral.txt
```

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

The stretch fixture compares 35 stereo frames from a frozen tape through
three triggers and a change from +12 to −5.1234 semitones. The pinned
`window.h` leaves a newly started window marked done, producing silence.
Use the unmodified earlier header that rearms the window. The player,
correlator and audio-buffer sources are identical at these revisions.

```sh
mkdir -p target/reference/clouds/dsp
git -C "$upstream" show 61d7146d9319bd1f24a17ebd54a2fc0679c311c4:clouds/dsp/window.h \
  > target/reference/clouds/dsp/window.h
c++ -std=c++14 -DTEST -O2 -ffp-contract=off -Itarget/reference -I"$upstream" \
  tests/reference/clouds_stretch.cc "$upstream/clouds/dsp/correlator.cc" \
  "$upstream/stmlib/dsp/units.cc" -o target/clouds-stretch
target/clouds-stretch > target/clouds_stretch.txt
diff -u tests/reference/clouds_stretch.txt target/clouds_stretch.txt
```
