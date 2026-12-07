# Braids performance controls

Send a pulse to `input_strike` to excite the selected oscillator and start its
attack-decay envelope. Retriggering during a note starts from the current level.

| Control | Effect |
| --- | --- |
| `ad_attack`, `ad_decay` | Select one of sixteen attack and decay times. |
| `ad_pitch`, `ad_timbre`, `ad_color` | Add the envelope to each oscillator parameter. Each depth runs from 0 to 15. |
| `ad_vca` | Apply the envelope to output gain. With any envelope destination enabled, Sync stops resetting the oscillator. |
| `scale`, `root` | Select one of 48 tunings and a root note. The quantizer holds a note across small pitch fluctuations. |
| `drift` | Select slow oscillator pitch variation from 0 to 4. |
| `signature`, `signature_seed` | Blend a nonlinear transfer curve into the output at strengths 0 to 4. The seed selects one of 16,384 repeatable curves. |
| `sample_rate`, `resolution` | Select one of seven sample-hold rates from 4 to 96 kHz and one of seven output bit masks. |

The processed voice updates pitch and timbre every 24 samples at 96 kHz.
It quantizes the base pitch before adding drift and envelope modulation.
The original 6-bit menu setting uses the 0xf800 mask.
Bit and sample reduction precede the gain stage and signature curve.
The default patch plays the original bank oscillator. The performance path
engages when an envelope destination, scale, drift, signature or reduction
is active. Once engaged it continues at 96 kHz through further control edits.
