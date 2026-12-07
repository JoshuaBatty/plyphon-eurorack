# Yarns

Each lane has a note-number control, a gate input and two outputs. The first
output is pitch CV in octaves above `reference`, or an audio oscillator when
`mode_a` through `mode_d` select a waveform. The second output is the gate.
Set `adaptive_tuning` to 1 to tune new notes against the pitches of recent
notes on all four lanes. Held notes keep their weight. Released notes lose
weight on each new attack.

Set `playback` to 1 to arpeggiate the held notes. Connect a clock to
`input_clock`. Each rising edge is one tick, equivalent to a MIDI clock
at 24 pulses per quarter note. `clock_division` selects the number of ticks
per step. `gate_ticks` sets the duration of each generated note.
A rising edge at `input_reset` restarts the pattern. With both edges together,
the first step plays immediately.

Choose one of the 22 rhythm masks with `arp_pattern`. For a Euclidean rhythm,
set `euclidean_length`, `euclidean_fill` and `euclidean_rotate`. Length zero
selects the rhythm mask. `arp_direction` selects up, down, up/down, random,
as played or chord. `arp_octaves` sets the melodic span from one to four
octaves. Single notes use output A. Chords use A through D in played order.
The gate inputs and MIDI note controls supply the held keys in both cases.

Set `playback` to 2 to play a phrase on output A with the same clock and
gate settings. A held key transposes the first note of the phrase to that
key. The most recently pressed key takes priority. Ties hold the preceding
gate. A slide joins the two notes without a gap. Enable `phrase_velocity_b`
to send the step velocity, scaled from zero to one, to output B.

Set `phrase_buffer` to a host buffer with two channels and one to 64 frames.
Each frame contains two integers. The first is a MIDI note from 0 to 127,
128 for a rest or 129 for a tie. The second is the velocity from 0 to 127.
Add 128 to the velocity for a slide. A buffer edit takes effect on the
next step. A missing or malformed buffer plays silence on the gate.

With `phrase_buffer` at its default of -1, playback uses the phrase recorded
in this synth. Set `record_mode` to 1 for a new phrase. Each incoming note
adds one step with the current `record_velocity` and `record_slide`.
Send a pulse to `input_record_rest` or `input_record_tie` to enter a rest
or tie. Set `record_mode` to 0 to stop. Recording wraps at 64 steps.
Mode 2 overdubs from the first step and wraps at the existing phrase length.
Overdubbing replaces the note and combines the existing velocity and slide
bits with those of the incoming step as in the original recorder.
