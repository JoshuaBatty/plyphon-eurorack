# Upstream sources

Émilie Gillet designed the original instruments. The firmware revision used
here is [pichenettes/eurorack at f4cfa76](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86).

| Crate data or code | Original files | Notice |
| --- | --- | --- |
| Rings modal bank, inharmonic string, plucker, limiter and tuning tables | `rings/dsp/{resonator,part,string}.cc`, `rings/dsp/{string,plucker,limiter}.h`, `rings/resources.cc` | [LICENSE-Rings](LICENSE-Rings) |
| Fractional delay, filter and fixed-point interpolation | `stmlib/dsp/{delay_line,filter}.h`, `stmlib/utils/{dsp,random}.h` | [LICENSE-2014](LICENSE-2014) and [LICENSE-Braids](LICENSE-Braids) |
| Braids wavetable banks, wave map, three FM modes, triple ring modulation and digital toy | `braids/digital_oscillator.cc`, `braids/parameter_interpolation.h`, `braids/resources.cc` | [LICENSE-Braids](LICENSE-Braids) |
| Plaits two-operator FM, harmonic oscillator, sine, ratio and FIR tables | `plaits/dsp/engine/{fm,additive}_engine.cc`, `plaits/dsp/oscillator/harmonic_oscillator.h`, `plaits/resources.cc` | [LICENSE-Plaits](LICENSE-Plaits) |
| Grids pattern map, Euclidean masks and interpolation | `grids/resources.cc`, `grids/pattern_generator.cc` | [NOTICE-Grids](NOTICE-Grids) and [crate licence](../LICENSE) |
| Marbles random loop | `marbles/random/random_sequence.h` | Copyright 2015 Emilie Gillet, MIT. See [LICENSE-Rings](LICENSE-Rings) for the notice. |
| Beads grain envelope and Stages segment behavior | `beads/dsp/grain_envelope.h`, `stages/segment_generator.cc` | Copyright 2017 Emilie Gillet, MIT. See [LICENSE-2017](LICENSE-2017). |

The Rust implementations adapt the algorithms to Plyphon sample rates and
buffers. The packed resources contain the upstream lookup values in
little-endian order. To reproduce them, run
`python tools/import_tables.py /path/to/eurorack` from the crate directory.
The Shades, Blinds and Veils graphs implement the published panel behavior.
Émilie Gillet's original hardware drawings are licensed under CC BY-SA 3.0.
The [mixer patch guide](../src/dsp/mixer/README.md) links each drawing and
the Veils designer's response model.

Plyphon is distributed under GPL-3.0-or-later.
