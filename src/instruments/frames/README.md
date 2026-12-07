# Frames

## Keyframes

Set `frame_buffer` to a five-channel Plyphon buffer containing one to 64 rows.
Each row is `[position, gain_a, gain_b, gain_c, gain_d]` in the range 0–1.
Order the rows by position, with distinct positions after 16-bit quantization.
The `frame` control scans the sequence. The first and last gains hold outside
their positions. Each lane uses its own curve between rows.

Hosts can replace the buffer to add, remove or reorder rows, or edit gains
in place. Changes take effect on the next control block. Set `frame_buffer`
to −1 to use the two endpoint controls. A missing or invalid buffer also
uses those controls. The buffer sample rate has no effect on the sequence.

## Poly LFO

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

## Clock and gain response

Select **Triggered keyframes** and send pulses to `input_advance`. Playback starts on the first stored row. A low sample below one third arms the next pulse. A sample above two thirds advances one row, including when the pulse is shorter than a host block. The last row wraps to the first. An unplugged or invalid buffer uses the two endpoint controls as its steps.

Set `out_frame_change` to a separate audio bus to receive a pulse of about 1 ms when a keyframe boundary changes. It works both when scanning with Frame and when advancing with pulses. Crossing the midpoints between keyframes rearms the output and suppresses repeated triggers while hovering at a single boundary. A value of −1 leaves the output disconnected.

Each `response_a` through `response_d` defaults to −1 for direct digital gain. A setting from 0 through 1 blends the original linearized and exponential VCA command, independently of interpolation easing. The software multiplier converts the original 12-bit code through the nominal 2164 gain curve. This response also works in Poly LFO mode. The fixture in `tests/reference/frames_response.cc` uses the original keyframer and `frames/resources.cc` to print the conversion codes.
