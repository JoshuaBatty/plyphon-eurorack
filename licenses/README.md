# Upstream sources

Émilie Gillet designed the original instruments. The firmware revision used
here is [pichenettes/eurorack at f4cfa76](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86).

| Crate data or code | Original files | Notice |
| --- | --- | --- |
| Yarns pitched audio oscillators, pitch increments and sine table | `yarns/voice.{h,cc}`, `yarns/resources.cc` | Copyright 2013 Emilie Gillet, MIT. See the [2013 notice](LICENSE-Peaks). |
| Elements mallet, plectrum and particle exciters, strike filter, damping and gain response | `elements/dsp/{exciter,voice}.cc`, `elements/resources/lookup_tables.py`, `stmlib/utils/random.{h,cc}` | [2014 MIT notice](LICENSE-2014) and [2012 MIT notice](LICENSE-Braids) |
| Edges fourth-voice oscillator, triangle and NES wave tables, pitch and sample-hold increments | `edges/digital_oscillator.{h,cc}`, `edges/resources.cc` | Copyright 2012 Emilie Gillet, GPL-3.0-or-later. See the [crate licence](../LICENSE). |
| Streams RMS compressor, threshold and gain response | `streams/compressor.{h,cc}`, `streams/gain.h`, `streams/resources.cc` | Copyright 2013, 2014 Emilie Gillet, MIT. See [LICENSE-2014](LICENSE-2014). |
| Clouds looping delay, stereo time stretch and tape readers | `clouds/dsp/{looping_sample_player.h,wsola_sample_player.h,audio_buffer.h,correlator.h,correlator.cc}` and [window.h at 61d7146](https://github.com/pichenettes/eurorack/blob/61d7146d9319bd1f24a17ebd54a2fc0679c311c4/clouds/dsp/window.h) | [LICENSE-2014](LICENSE-2014) |
| Rings modal bank, inharmonic and sympathetic strings, Bryan Noll’s monophonic chord voicings, chord selection, plucker, limiter and tuning tables | `rings/cv_scaler.cc`, `rings/dsp/{resonator,part,string}.cc`, `rings/dsp/{part,string,plucker,limiter}.h`, `rings/resources.cc` | [LICENSE-Rings](LICENSE-Rings) |
| Fractional delay, filter, cosine oscillator, pitch conversion and fixed-point interpolation | `stmlib/dsp/{delay_line,filter,cosine_oscillator,units}.h`, `stmlib/utils/{dsp,random}.h` | [LICENSE-2014](LICENSE-2014) and [LICENSE-Braids](LICENSE-Braids) |
| Braids wavetable banks, wave map, three FM modes, triple ring modulation, digital toy, HARM additive oscillator and four digital filter oscillators | `braids/digital_oscillator.cc`, `braids/parameter_interpolation.h`, `braids/resources.cc` | [LICENSE-Braids](LICENSE-Braids) |
| Plaits FM, harmonic, waveshaping filtered noise and wavetable engines, low-pass gate, internal decay modulation and oscillator tables | `plaits/dsp/engine/{fm,additive,waveshaping,noise,wavetable}_engine.cc`, `plaits/dsp/oscillator/{harmonic_oscillator,oscillator,wavetable_oscillator}.h`, `plaits/dsp/noise/clocked_noise.h`, `plaits/dsp/voice.{h,cc}`, `plaits/dsp/envelope.h`, `plaits/dsp/fx/low_pass_gate.h`, `plaits/resources.cc`, `stmlib/dsp/{dsp,filter,limiter,polyblep}.h` | [LICENSE-Plaits](LICENSE-Plaits), [LICENSE-Braids](LICENSE-Braids), [LICENSE-2014](LICENSE-2014), [LICENSE-Rings](LICENSE-Rings) and [LICENSE-2017](LICENSE-2017) |
| Plaits granular formant, virtual analog three drum engines, chord and swarm | `plaits/dsp/engine/{grain,virtual_analog,bass_drum,snare_drum,hi_hat,chord,swarm}_engine.cc`, `plaits/dsp/oscillator/{grainlet,z,variable_shape,variable_saw}_oscillator.h`. `plaits/dsp/drums/{analog_bass_drum,synthetic_bass_drum,analog_snare_drum,synthetic_snare_drum,hi_hat}.h` with `plaits/dsp/fx/overdrive.h`, `plaits/dsp/chords/chord_bank.cc` and `plaits/dsp/oscillator/{string_synth_oscillator,sine_oscillator,wavetable_oscillator}.h`. Adapted from [Transit's Rust port](https://github.com/transit-audio/transit/tree/59a7d13736199fffe421bdf9f6ce352a15dc91ef/crates/macro-osc), based on [Oliver Rockstedt’s port](https://github.com/sourcebox/mi-plaits-dsp-rs/tree/effe9864bb67d23aaf5724722ac1ce165d4e7c9f). | [Rust port MIT notice](LICENSE-Plaits-Rust), [Plaits](LICENSE-Plaits) and [stmlib](LICENSE-Braids) |
| Plaits modal and string resonators, exciters and tuning tables | `plaits/dsp/engine/{modal,string}_engine.cc`, `plaits/dsp/physical_modelling/{modal_voice,resonator,string,string_voice}.cc`, `plaits/dsp/physical_modelling/{delay_line,resonator}.h`, `plaits/dsp/noise/dust.h`, `plaits/resources.cc` | [Plaits](LICENSE-Plaits), [stmlib](LICENSE-Braids) and [2014](LICENSE-2014) notices |
| Plaits wave terrain, string machine, chiptune and the square and NES triangle oscillators | `plaits/dsp/engine2/{wave_terrain,string_machine,chiptune}_engine.cc`, `plaits/dsp/engine2/arpeggiator.h`, `plaits/dsp/fx/ensemble.h`, `plaits/dsp/oscillator/{nes_triangle,super_square}_oscillator.h` | [Plaits 2021](LICENSE-Plaits-2021), [Plaits](LICENSE-Plaits) and [Rust port](LICENSE-Plaits-Rust) |
| Plaits six-operator FM, envelopes, LFO and three factory banks | `plaits/dsp/engine2/six_op_engine.cc`, `plaits/dsp/fm/*`, `plaits/resources.cc`. Envelope, patch and DX parameter code adapted from the Rust port. | [Plaits 2021](LICENSE-Plaits-2021) and [Rust port](LICENSE-Plaits-Rust) |
| Plaits virtual analog VCF and phase distortion | `plaits/dsp/engine2/{virtual_analog_vcf,phase_distortion}_engine.cc`, `plaits/dsp/oscillator/variable_shape_oscillator.h` | [Plaits 2021](LICENSE-Plaits-2021) and [Plaits](LICENSE-Plaits) |
| Plaits formant, SAM and LPC speech synthesis and factory phonemes and words | `plaits/dsp/engine/speech_engine.cc`, `plaits/dsp/speech/*` (the upstream word data is identified as extracted from TI ROMs), `plaits/resources.cc` | [Plaits](LICENSE-Plaits) |
| Plaits particle noise and diffuser | `plaits/dsp/engine/particle_engine.cc`, `plaits/dsp/noise/particle.h`, `plaits/dsp/fx/{diffuser,fx_engine}.h`, `stmlib/dsp/cosine_oscillator.h` | [Plaits](LICENSE-Plaits) and [stmlib](LICENSE-Braids) |
| Tides 2018 looping ratio ramps, selector and ratio banks | `tides2/ramp_generator.h`, `tides2/poly_slope_generator.{h,cc}`, `stmlib/dsp/{hysteresis_quantizer,parameter_interpolator}.h` | MIT. See the notices for [2017](LICENSE-2017) and [2015](LICENSE-Rings). |
| Tides output filter, fold curves and pitch-dependent fold attenuation | `tides/generator.cc`, `tides/resources.cc` | Copyright 2013 Emilie Gillet, MIT. See [2013 MIT notice](LICENSE-Peaks). |
| Frames transition curves, four-channel Poly LFO, waveforms and phase increments | `frames/keyframer.cc`, `frames/poly_lfo.{h,cc}`, `frames/resources.cc` | Copyright 2013 Emilie Gillet, MIT. See [2013 MIT notice](LICENSE-Peaks). |
| Peaks resonant bass drum and snare, excitation and resonator tables | `peaks/drums/{bass_drum,snare_drum}.{h,cc}`, `peaks/drums/{excitation,svf}.h`, `peaks/resources.cc`, `stmlib/utils/random.{h,cc}` | [LICENSE-Peaks](LICENSE-Peaks) and [2012 MIT notice](LICENSE-Braids) |
| Grids patterns, clock, interpolation and random generator | `grids/resources.cc`, `grids/pattern_generator.{h,cc}`, `grids/clock.{h,cc}`, `avrlib/random.{h,cc}`, `avrlib/op.h` | [NOTICE-Grids](NOTICE-Grids) and [crate licence](../LICENSE) |
| Branches threshold table, random generator and gate routing | `branches/branches.cc` | Copyright 2012 Emilie Gillet, GPL-3.0-or-later. See [NOTICE-Grids](NOTICE-Grids) and [crate licence](../LICENSE). |
| Marbles T generator, random loop, timing, distributions and pitch ratios | `marbles/random/t_generator.{h,cc}`, `marbles/random/{random_sequence,random_generator,distributions}.h`, `marbles/ramp/{slave_ramp.h,ramp_extractor.cc}`, `marbles/resources.cc`, `stmlib/dsp/{units.cc,hysteresis_quantizer.h}` | [LICENSE-Marbles](LICENSE-Marbles) |
| Beads grain envelope and Stages segment behavior and free-running LFO shape | `beads/dsp/grain_envelope.h`, `stages/segment_generator.cc` | Copyright 2017 Emilie Gillet, MIT. See [LICENSE-2017](LICENSE-2017). |
| Beads wavetable grains and 192 integrated waves | `beads/dsp/{wavetable_grain,wavetable_granular_player,wavetable_voice}.h`, `beads/resources.cc`, `beads/resources/wavetables.py`. Banks G and H use the Braids source waves in `beads/resources/waves.bin`. | Emilie Gillet, MIT. See the [2017 DSP](LICENSE-2017), [2016 table](LICENSE-Plaits) and [2012 Braids](LICENSE-Braids) notices. |
| Warps cross-modulation, resampling filters, wavefolder transfer curve, quadrature frequency shifter and carrier waves | `warps/dsp/{modulator.cc,modulator.h,parameters.h,sample_rate_converter.h,sample_rate_conversion_filters.h,quadrature_transform.h,quadrature_oscillator.h}`, `warps/resources.cc` | Copyright 2014, 2015 Emilie Gillet, MIT. See the notices for [2014](LICENSE-2014) and [2015](LICENSE-Rings). |

The Rust implementations adapt the algorithms to Plyphon sample rates and
buffers. The packed resources contain the upstream lookup values in
little-endian order. To reproduce them, run
`python tools/import_tables.py /path/to/eurorack` from the crate directory.
The Shades, Blinds and Veils graphs implement the published panel behavior.
Émilie Gillet's original hardware drawings are licensed under CC BY-SA 3.0.
The [mixer patch guide](../src/dsp/mixer/README.md) links each drawing and
the Veils designer's response model.

The Ripples and Shelves signal models use the circuit topology described in
Tyler Coy’s [Ripples](https://github.com/VCVRack/AudibleInstruments/blob/a1cd335ec6ac44e8be55891854015bf0763f8552/src/Ripples/ripples.hpp)
and [Shelves](https://github.com/VCVRack/AudibleInstruments/blob/a1cd335ec6ac44e8be55891854015bf0763f8552/src/Shelves/shelves.hpp)
models, copyright (C) 2020 Tyler Coy, GPL-3.0-or-later. This crate uses
scalar Rust filters and its own integration and soft-limiting methods.
The [crate licence](../LICENSE) includes the licence terms.

Plyphon is distributed under GPL-3.0-or-later.
