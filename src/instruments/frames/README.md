# Frames Poly LFO

Select **Poly LFO** (`mode = 1`) for four coupled wavetable oscillators.
Each lane multiplies its input plus `offset` by its oscillator gain.
Patch audio into the four inputs for amplitude modulation. For unipolar
control voltages, route the inputs to silent buses and set `offset = 1`.
Output 5 is the sum of the four lanes.

| Control | Effect |
| --- | --- |
| `frame` | Sets the first oscillator’s speed from about 0.018 Hz to 147 Hz. |
| `lfo_shape` | Crossfades between adjacent waveforms in the original table. |
| `lfo_shape_spread` | Offsets each successive lane’s waveform selection. The index wraps at the ends. At 0.5 all lanes use the same waveform. |
| `lfo_spread` | Below 0.5 each successive lane runs faster, up to an octave per lane. At 0.5 all phases lock together. Above 0.5 each successive lane leads in phase by up to a quarter cycle. |
| `lfo_coupling` | Below 0.5 the previous lane’s sine modulates phase. Above 0.5 the next lane does so. At 0.5 the lanes run uncoupled. |

The gains update once per four timer periods, about 32.028 kHz. Each host
sample reads the latest gain. The original instrument converts this 16-bit
linear gain into a 12-bit logarithmic control voltage for its analog VCA.
The digital multiplier uses the linear command divided by 65,535.
Switching to Keyframer pauses the oscillator phases.
