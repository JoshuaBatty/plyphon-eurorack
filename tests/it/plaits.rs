use super::collection::render_at;

#[test]
fn oscillators_track_upstream_through_pitch_and_curve_changes() {
    for (model, reference) in [
        (2., include_str!("../reference/plaits_waveshaping.txt")),
        (4., include_str!("../reference/plaits_wavetable.txt")),
        (5., include_str!("../reference/plaits_grain.txt")),
        (7., include_str!("../reference/plaits_bass_drum.txt")),
        (8., include_str!("../reference/plaits_snare_drum.txt")),
        (9., include_str!("../reference/plaits_hi_hat.txt")),
        (10., include_str!("../reference/plaits_chord.txt")),
        (11., include_str!("../reference/plaits_swarm.txt")),
        (12., include_str!("../reference/plaits_modal.txt")),
        (13., include_str!("../reference/plaits_string.txt")),
        (
            16.,
            include_str!("../reference/plaits_virtual_analog_vcf.txt"),
        ),
        (
            17.,
            include_str!("../reference/plaits_phase_distortion.txt"),
        ),
        (21., include_str!("../reference/plaits_wave_terrain.txt")),
        (22., include_str!("../reference/plaits_string_machine.txt")),
        (23., include_str!("../reference/plaits_chiptune.txt")),
        (14., include_str!("../reference/plaits_particle.txt")),
        (6., include_str!("../reference/plaits_virtual_analog.txt")),
    ] {
        check_engine(model, reference, false);
    }
}

#[test]
fn drum_and_resonator_strikes_match_the_original_envelopes_and_retriggers() {
    for (model, reference) in [
        (7., include_str!("../reference/plaits_bass_drum_struck.txt")),
        (
            8.,
            include_str!("../reference/plaits_snare_drum_struck.txt"),
        ),
        (9., include_str!("../reference/plaits_hi_hat_struck.txt")),
        (12., include_str!("../reference/plaits_modal_struck.txt")),
        (13., include_str!("../reference/plaits_string_struck.txt")),
        (23., include_str!("../reference/plaits_chiptune_struck.txt")),
    ] {
        check_engine(model, reference, true);
    }
}

#[test]
fn speech_vowels_and_five_word_banks_match_scan_and_triggered_playback() {
    check_engine(15., include_str!("../reference/plaits_speech.txt"), false);
    check_engine(
        15.,
        include_str!("../reference/plaits_speech_struck.txt"),
        true,
    );
}

#[test]
fn all_96_six_operator_patches_match_their_native_scan_and_release() {
    for (bank, open, struck) in [
        (
            18.,
            include_str!("../reference/fm_bank0.txt"),
            include_str!("../reference/fm_bank0_gate.txt"),
        ),
        (
            19.,
            include_str!("../reference/fm_bank1.txt"),
            include_str!("../reference/fm_bank1_gate.txt"),
        ),
        (
            20.,
            include_str!("../reference/fm_bank2.txt"),
            include_str!("../reference/fm_bank2_gate.txt"),
        ),
    ] {
        check_engine(bank, open, false);
        check_engine(bank, struck, true);
    }
}

fn check_engine(selection: f32, reference: &str, strike: bool) {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 47872.34,
        block_size: 64,
        input_channels: 1,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.plaits")
        .unwrap();
    let model = def.param_index("model").unwrap();
    def.params[model].default = selection;
    let six_op = (18. ..=20.).contains(&selection);
    let length = match selection as u32 {
        18..=20 => 1536,
        15 => 12288,
        14 => 3840,
        _ => 384,
    };
    let mut gates = vec![0.; length];
    if strike {
        for (key, value) in [("lpg_mode", 1.), ("input_lpg", 2.)] {
            let index = def.param_index(key).unwrap();
            def.params[index].default = value;
        }
        if selection == 15. {
            for (key, value) in [("speech_prosody", 0.7), ("speech_speed", -0.3)] {
                let index = def.param_index(key).unwrap();
                def.params[index].default = value;
            }
        }
        gates[0] = 1.;
        gates[180] = 1.;
        if six_op {
            gates.fill(0.);
            gates[0..300].fill(1.);
            gates[708..852].fill(1.);
        }
    }
    let controls =
        ["frequency", "harmonics", "timbre", "morph"].map(|name| def.param_index(name).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut reference = reference
        .split_whitespace()
        .map(|word| word.parse::<f32>().unwrap());
    let fm_patches: [_; 32] = std::array::from_fn(|i| {
        [
            110. * (1u32 << (i % 4)) as f32,
            (i as f32 + 0.5) / (32. * 1.02),
            ((i * 7) % 13) as f32 / 12.,
            ((i * 3) % 11) as f32 / 10.,
        ]
    });
    let controls_table: &[[f32; 4]] = if six_op {
        &fm_patches
    } else if selection == 15. {
        &[
            [220., 0., 0.68, 0.37],
            [440., 0.165, 0.17, 0.99],
            [220., 0.28, 0.5, 0.75],
            [440., 0.37, 0.7, 0.3],
            [220., 0.49, 0.75, 0.2],
            [440., 0.60, 0.5, 1.],
            [220., 0.70, 0.1, 0.75],
            [880., 0.81, 0.42, 0.05],
            [440., 0.98, 0.85, 0.94],
        ]
    } else if selection == 14. {
        &[
            [220., 0.15, 0.95, 0.05],
            [440., 0.98, 0.85, 0.02],
            [7040., 0.2, 1., 0.8],
            [880., 0.59, 0.42, 0.1],
        ]
    } else {
        &[
            [220., 0.15, 0., 0.],
            [440., 0.98, 0.85, 1.],
            [7040., 0.2, 1., 0.8],
            [880., 0.59, 0.42, 0.65],
        ]
    };
    for &settings in controls_table {
        for (control, value) in controls.into_iter().zip(settings) {
            host.set_control(node, control, value).unwrap();
        }
        let mut output = vec![0.; 2 * length];
        world.fill_duplex(&mut output, 2, &gates, 1);
        for i in if six_op {
            [48, 89, 197, 381, 600, 875, 1206, 1532]
        } else if selection == 15. {
            [0, 11, 103, 383, 1201, 4803, 9191, 12287]
        } else if selection == 14. {
            [0, 5, 11, 45, 383, 1023, 2801, 3839]
        } else {
            [0, 5, 11, 19, 45, 103, 225, 381]
        } {
            for lane in 0..2 {
                let actual = output[2 * i + lane] / 0.35;
                let raw = reference.next().unwrap();
                let expected = match selection as u32 {
                    4 => (raw * 0.6).clamp(-1., 1.),
                    5 => (raw * [0.7, 0.6][lane]).clamp(-1., 1.),
                    6..=10 => (raw * 0.8).clamp(-1., 1.),
                    12..=13 | 15 => (raw * if lane == 0 { 1. } else { 0.8 }).clamp(-1., 1.),
                    23 => (raw * 0.5).clamp(-1., 1.),
                    22 => (raw * 0.8).clamp(-1., 1.),
                    17 | 21 => (raw * 0.7).clamp(-1., 1.),
                    18..=20 | 16 | 14 => raw.clamp(-1., 1.),
                    _ => raw,
                };
                // Vowel strikes also pass through the separate LPG after this raw-engine reference.
                if selection == 15. && strike && settings[1] < 0.49 {
                    continue;
                }
                assert!(
                    (actual - expected).abs() < 0.00002,
                    "model {selection}, {settings:?}, frame {i}, lane {lane}: {actual} vs {expected}"
                );
            }
        }
    }
    assert!(reference.next().is_none());
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
}

#[test]
fn block_oscillators_follow_the_lpg_across_host_blocks() {
    for model in [4, 5, 6, 10, 11, 12, 13] {
        for rate in [44100., 96000.] {
            let params = [("model", model as f32), ("lpg_mode", 1.), ("input_lpg", 2.)];
            let mut gate = [0.; 3072];
            gate[150] = 1.;
            let render = |block| render_at("eurorack.plaits", &params, &gate, 2, rate, block);
            let out = render(16);
            assert_eq!(out, render(128));
            assert!(out[..300].iter().all(|&v| v == 0.));
            for lane in 0..2 {
                assert!(out[300 + lane..].iter().step_by(2).any(|v| v.abs() > 1e-3));
            }
        }
    }
}

#[test]
fn waveshaper_level_cv_and_pitch_follow_host_rates_across_block_sizes() {
    for rate in [44100., 96000.] {
        let render = |mode, block| {
            render_at(
                "eurorack.plaits",
                &[
                    ("model", 2.),
                    ("frequency", 440.),
                    ("timbre", 0.),
                    ("lpg_mode", mode),
                    ("input_lpg", 2.),
                    ("lpg_colour", 1.),
                ],
                &[0.5; 8192],
                2,
                rate,
                block,
            )
        };
        let dry = render(0., 16);
        assert_eq!(dry, render(0., 128));
        // Zero timbre leaves a sine on AUX even when the main wave is shaped.
        let rising = dry
            .as_chunks::<2>()
            .0
            .windows(2)
            .filter(|frames| frames[0][1] < 0. && frames[1][1] >= 0.)
            .count();
        assert!((rising as f64 - 8192. * 440. / rate).abs() < 1.);
        for (actual, raw) in render(2., 64)[2048..].iter().zip(&dry[2048..]) {
            assert!((actual - raw * (0.65 / 0.8)).abs() < 0.00001);
        }
    }
}

#[test]
fn waveshaping_uses_default_controls_for_nonfinite_inputs() {
    let render = |knobs: &[(&str, f32)]| {
        let mut params = vec![("model", 2.), ("input_lpg", 2.), ("lpg_mode", 1.)];
        params.extend_from_slice(knobs);
        render_at("eurorack.plaits", &params, &[1.; 512], 2, 48000., 16)
    };
    assert_eq!(
        render(&[]),
        render(&[
            ("frequency", f32::NAN),
            ("harmonics", f32::INFINITY),
            ("timbre", f32::NEG_INFINITY),
            ("morph", f32::NAN),
            ("decay", f32::NAN),
            ("lpg_colour", f32::NAN),
        ])
    );
}

#[test]
fn trigger_and_level_follow_the_original_stereo_voice() {
    // Original signed DAC words from tests/reference/plaits_lpg.cc.
    let references = [
        [
            [1, 1],
            [1, 1],
            [17, -6],
            [-338, 272],
            [1175, 223],
            [1662, -20026],
            [14158, -15515],
            [-13142, -17759],
            [-6531, 3287],
            [11308, -8338],
            [16755, -14784],
            [-15194, 14318],
            [-6860, 4246],
        ],
        [
            [45, 59],
            [-161, -8562],
            [716, -8410],
            [-2328, -93],
            [1358, 884],
            [-3465, -9568],
            [-1703, -9950],
            [-1779, -6980],
            [-310, -2369],
            [16229, -8048],
            [16493, -13847],
            [-15203, 14363],
            [-6890, 4268],
        ],
    ];
    for (i, words) in references.into_iter().enumerate() {
        let trigger = i == 0;
        let mut cv = [0.; 1920];
        cv[24..240].fill(if trigger { 1. } else { 0.2 });
        if trigger {
            cv[960] = 1.;
        } else {
            cv[960..1104].fill(0.8);
        }
        let params = [
            ("model", 1.),
            ("input_lpg", 2.),
            ("lpg_mode", (i + 1) as f32),
            ("decay", 0.25),
            ("lpg_colour", 0.3),
        ];
        let out = render_at("eurorack.plaits", &params, &cv, 2, 47872.34, 16);
        assert_eq!(
            out,
            render_at("eurorack.plaits", &params, &cv, 2, 47872.34, 128)
        );
        for (frame, pair) in [
            24, 71, 72, 86, 121, 211, 287, 570, 955, 1017, 1065, 1175, 1680,
        ]
        .into_iter()
        .zip(words)
        {
            for (lane, word) in pair.into_iter().enumerate() {
                // Undo the graph's 0.35 gain and apply the original additive output gain and DAC polarity.
                let converted = 1 + (out[2 * frame + lane] * (-32767. * 0.8 / 0.35)) as i32;
                assert!(
                    (converted - word).abs() <= 1,
                    "mode {i}, frame {frame}, lane {lane}: {converted} vs {word}"
                );
            }
        }
    }
}

#[test]
fn fm_tracks_short_triggers_and_level_control_at_host_rates() {
    for rate in [44100., 96000.] {
        let mut cv = [0.; 4096];
        let mut short = cv;
        short[35] = 0.7;
        cv[35..100].fill(0.7);
        let render = |mode, signal: &[f32], decay, colour| {
            render_at(
                "eurorack.plaits",
                &[
                    ("input_lpg", 2.),
                    ("lpg_mode", mode),
                    ("decay", decay),
                    ("lpg_colour", colour),
                ],
                signal,
                2,
                rate,
                64,
            )
        };
        let ping = render(1., &short, 0., 0.);
        assert_eq!(ping, render(1., &cv, 0., 0.));
        assert!(ping[..(35 + rate as usize / 1000) * 2]
            .iter()
            .all(|&x| x == 0.));
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
        let long = render(1., &cv, 1., 0.);
        assert!(energy(&long[4096..]) > 2. * energy(&ping[4096..]));
        cv.fill(0.5);
        let filtered = render(2., &cv, 0.5, 0.);
        let clear = render(2., &cv, 0.5, 1.);
        let dry = render(0., &cv, 0.5, 0.);
        // Full colour removes filtering. A half-scale CV settles to the Plaits compressed gain.
        let expected = 1.3 * 0.5 / (0.3 + 0.5);
        for (&actual, &raw) in clear[4096..].iter().zip(&dry[4096..]) {
            assert!((actual - raw * expected).abs() < 0.00001);
        }
        assert!(filtered[4096..]
            .iter()
            .zip(clear[4096..].iter())
            .any(|(a, b)| (a - b).abs() > 0.005));
    }
}

#[test]
fn previous_plaits_unit_arities_keep_their_continuous_outputs() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let expected = render_at("eurorack.plaits", &[], &[0.; 512], 2, 48000., 64);
    for count in [5, 9, 11, 14, 16] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            input_channels: 1,
            output_channels: 2,
            sample_rate: 48000.,
            block_size: 64,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.plaits")
            .unwrap();
        def.units
            .iter_mut()
            .find(|unit| unit.name == "EurorackOscillatorVoice")
            .unwrap()
            .inputs
            .truncate(count);
        host.add_synthdef(def);
        host.synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut out = vec![0.; 1024];
        world.fill_duplex(&mut out, 2, &[0.; 512], 1);
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
        assert_eq!(out, expected, "{count} inputs");
    }
}
