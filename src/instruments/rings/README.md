# Rings resonator models

Patch audio to `input_excitation` and a gate to `input_strum`. A rising edge
starts a new note. Frequency sets the played pitch in hertz. To supply tonic
and note independently, patch semitone offsets to `input_note` and use
Frequency as the tonic. A bus index of −1 disconnects that input.

| Model | Sound and controls |
| --- | --- |
| 0. Modal | Structure sets the spacing of the resonances. Position weights the partials at each pickup. |
| 1. Inharmonic string | Structure changes string dispersion. Brightness and damping set the losses in the delay loop. |
| 2. Sympathetic strings | Structure spreads the tuning of the string bank. The internal plucker drives the first string and its pickups excite the others. External audio drives all the strings assigned to the active voice. |
| 3. Quantized chords | Structure selects octave, fifth, sus4, minor, m7, m9, m11, 6/9, M9, M7 and major at 0.1 intervals. Each boundary holds the previous chord within ±0.01 of its midpoint. The voicing changes with the voice count. |
| 4. FM voice | Structure sets the ratio of the two operators. Position sets signed feedback. External audio drives a three-band envelope follower. A strum can start the internal envelope. High damping fades into continuous oscillation. |
| 5. String and reverb | Position crossfades the dispersive string’s pickups before they enter the stereo reverb. Damping changes decay and wet mix. Brightness filters the reverb tail. |
| 6. String synth | Strums play chords with up to twelve sounding notes. Structure selects the chord. Brightness blends square and saw stops. Damping sets the attack and decay, reaching a continuous drone at its upper limit. |

In String synth, `string_synth_fx` selects one of six stereo effects. Position
sweeps the vowel in either formant mode, or adjusts the chorus, ensemble or
reverb. External audio joins the oscillators before the effect. Strums rotate
through the voice groups in order.

Polyphony sets the voice count from one to four. In mono the two outputs
carry separate pickups. With multiple voices, successive notes keep ringing.
The first output carries voices 1 and 3; the second carries voices 2 and 4.
Three voices use the repeating order 2, 1, 3, 2, 1, 3, 2, 1. Multivoice
modal banks use 28, 16 or 12 partials per voice at two, three or four voices.
Sympathetic banks use four strings per voice at two voices and two strings per
voice at three or four voices. Changing the model or voice count starts a
fresh resonator bank.

The multivoice engine runs at 48 kHz, retunes at 24-sample intervals and
latches host gate edges between native samples. The monophonic patch keeps
its original signal path when the note input is disconnected.
