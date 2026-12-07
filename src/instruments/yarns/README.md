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
