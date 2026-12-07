# Peaks functions

Both channels can run different functions. Set `mode_a` or `mode_b` and
supply its four parameters with `a1`–`a4` or `b1`–`b4`. All four
parameters use the range 0–1.

| Mode | First | Second | Third | Fourth |
| --- | --- | --- | --- | --- |
| 8 · Pulse shaper | Initial delay | Pulse length | Repeat interval | Extra repetitions (0–7) |
| 9 · Pulse randomizer | Acceptance probability | Repeat probability | Mean delay | Delay variation |
| 10 · Bouncing ball | Gravity | Bounce retention | Starting height | Starting velocity (0.5 is still) |
| 11 · Four-step sequencer | Step 1 | Step 2 | Step 3 | Step 4 |
| 12 · Original ADSR | Attack | Decay | Sustain | Release |
| 13 · Shapeable LFO | Rate | Waveform | Shape | Reset phase |
| 14 · Tap LFO | Level | Waveform | Shape | Reset phase |
| 15 · Number station tones | Tone | Digit change probability | Noise | Distortion |
| 16 · Number station digits | Voice pitch | Digit change probability | Noise | Distortion |

A rising trigger launches the ball, advances the sequencer, or starts a
pulse train. A trigger on B also arms the sequencer on A to return to
step 1 on its next clock. The step outputs span −0.625 to about +0.625.
Number station renders four native samples together. Its first output follows the first three 48 kHz sampling intervals. Pulse outputs are 0 or 0.625. The pulse processors check for new triggers
on their 12 kHz clock. Shorter incoming triggers are latched until a tick.
