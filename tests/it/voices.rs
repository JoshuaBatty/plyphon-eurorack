use super::collection::render_at;

// Checkpoints come from the pinned C++ engines run by tests/reference/voices.cc.
// Both oscillators pass through a 0.35 output gain in the bundled graphs.
#[test]
fn braids_matches_the_fixed_point_firmware_at_96khz() {
    let mut sync = [0.; 512];
    sync[64] = 1.;
    let references = [
        [1471, 8182, 32338, 32158, -26643, -31363, -3493, 32567],
        [12239, 9203, -6849, -18010, 17141, 13009, 16236, -22297],
        [22774, 19558, 2382, -32334, 15349, -32505, -4820, 29711],
        [-15354, -14304, -3286, 437, -9426, 1264, -3714, 1221],
        [10804, 7052, 7052, 15426, 9696, -15867, 9035, -19834],
    ];
    for (i, expected) in references.iter().enumerate() {
        let model = (i + 2) as f32;
        let out = render_at(
            "eurorack.braids",
            &[
                ("model", model),
                ("frequency", 440.),
                ("color", 0.5),
                ("timbre", 0.75),
            ],
            &sync,
            1,
            96000.,
            16,
        );
        for (k, expected) in [64, 68, 81, 112, 148, 210, 307, 455]
            .into_iter()
            .zip(expected)
        {
            let word = (out[k] * (32768. / 0.35)).round() as i32;
            assert_eq!(word, *expected, "model {model}, frame {k}");
        }
    }
}

#[test]
fn plaits_harmonic_and_drawbar_outputs_match_the_firmware() {
    let out = render_at(
        "eurorack.plaits",
        &[("model", 1.)],
        &[0.; 512],
        2,
        47872.34,
        16,
    );
    let expected = [
        (0, [0.007839127, 0.002642915]),
        (12, [0.7063363, -0.549575]),
        (25, [-0.613786, -0.924031]),
        (71, [-0.8866697, 0.4461609]),
        (150, [0.05731039, -0.05498458]),
        (257, [0.2624993, -0.124923]),
        (403, [0.05787655, -0.05522851]),
    ];
    for (k, pair) in expected {
        for lane in 0..2 {
            let sample = out[k * 2 + lane] / 0.35;
            assert!(
                (sample - pair[lane]).abs() < 0.0001,
                "frame {k}, lane {lane}: {sample} vs {}",
                pair[lane]
            );
        }
    }
}

#[test]
fn rings_string_pickups_match_an_external_firmware_impulse() {
    let mut input = [0.; 512];
    input[64] = 0.5;
    let out = render_at(
        "eurorack.rings",
        &[("model", 1.), ("input_strum", 8.)],
        &input,
        2,
        48000.,
        16,
    );
    let expected = [
        (65, [0.00034801755, 0.]),
        (68, [0.009314641, 0.]),
        (73, [0.029933665, 0.]),
        (123, [-0.00007217399, 0.011441284]),
        (128, [-0.00007666751, 0.029820465]),
        (283, [0.00889345, -0.00007782534]),
        (288, [0.016767435, -0.00007774433]),
        (344, [-0.0001302834, 0.017515738]),
        (499, [0.007443387, -0.00015021622]),
    ];
    for (k, pair) in expected {
        for lane in 0..2 {
            let sample = out[k * 2 + lane];
            assert!(
                (sample - pair[lane]).abs() < 0.00005,
                "frame {k}, lane {lane}: {sample} vs {}",
                pair[lane]
            );
        }
    }
}

#[test]
fn strum_plucks_the_string_and_structure_changes_its_decay() {
    let mut input = [0.; 8192];
    input[64] = 1.;
    for rate in [44100., 48000., 96000.] {
        let pluck = |structure| {
            render_at(
                "eurorack.rings",
                &[
                    ("model", 1.),
                    ("input_excitation", 8.),
                    ("structure", structure),
                ],
                &input,
                2,
                rate,
                64,
            )
        };
        let harmonic = pluck(0.25);
        let stiff = pluck(0.75);
        assert!(harmonic[..128].iter().all(|&x| x == 0.));
        assert!(stiff.iter().chain(&harmonic).all(|x| x.is_finite()));
        let energy = |data: &[f32]| data.iter().map(|x| x * x).sum::<f32>();
        let difference: Vec<_> = stiff[2048..]
            .iter()
            .zip(&harmonic[2048..])
            .map(|(a, b)| a - b)
            .collect();
        assert!(energy(&harmonic[2048..]) > 0.01);
        assert!(energy(&difference) > 0.01 * energy(&harmonic[2048..]));
    }
}
#[test]
fn oscillator_control_clocks_are_independent_of_the_host_block_size() {
    let sync = [0.; 768];
    for (name, model, width) in [("eurorack.braids", 2., 1), ("eurorack.plaits", 1., 2)] {
        let small = render_at(name, &[("model", model)], &sync, width, 48000., 16);
        let large = render_at(name, &[("model", model)], &sync, width, 48000., 128);
        assert_eq!(small, large, "{name}");
    }
}

#[test]
fn rings_sympathetic_strings_follow_both_exciter_paths() {
    let frames = [97, 104, 151, 318, 557, 1000, 1512, 2501];
    let references = [
        [
            [0.006521345, 0.],
            [0.08224428, 0.],
            [-0.000158946, 0.0007140812],
            [0.04553844, -0.0002414617],
            [0.002654644, 0.001011073],
            [0.001005715, 0.01088344],
            [0.003340102, -0.0009240903],
            [0.01713894, -0.001593709],
        ],
        [
            [-0.001020484, 0.],
            [-0.05303708, 0.],
            [-0.2809925, -0.0007796685],
            [-0.04680227, -0.05960362],
            [0.09097587, -0.04414163],
            [0.06729628, -0.007452177],
            [0.03553605, -0.1079321],
            [0.06247056, 0.0008151865],
        ],
    ];
    for (internal, expected) in references.into_iter().enumerate() {
        let mut input = [0.; 3072];
        input[96] = if internal == 1 { 1. } else { 0.5 };
        let silent_bus = if internal == 1 {
            "input_excitation"
        } else {
            "input_strum"
        };
        let params = [
            ("model", 2.),
            ("sympathetic_exciter", internal as f32),
            ("structure", 0.4),
            (silent_bus, 8.),
        ];
        let out = render_at("eurorack.rings", &params, &input, 2, 48000., 16);
        for (frame, reference) in frames.into_iter().zip(expected) {
            for (lane, sample) in reference.into_iter().enumerate() {
                let actual = out[frame * 2 + lane];
                assert!(
                    (actual - sample).abs() < 0.000003,
                    "exciter {internal}, frame {frame}, lane {lane}: {actual} vs {sample}"
                );
            }
        }
        assert_eq!(
            out,
            render_at("eurorack.rings", &params, &input, 2, 48000., 128)
        );
    }
}

#[test]
fn sympathetic_tuning_tracks_the_lower_octave_and_upper_chord_at_host_rates() {
    for rate in [44_100., 96_000.] {
        let mut input = vec![0.; rate as usize / 4 / 64 * 64];
        input[96] = 0.5;
        let render = |structure| {
            let patch = [
                ("model", 2.),
                ("sympathetic_exciter", 0.),
                ("structure", structure),
                ("damping", 0.65),
                ("input_strum", 8.),
            ];
            render_at("eurorack.rings", &patch, &input, 2, rate, 64)
        };
        let power = |out: &[f32], hz: f64| {
            let mut re = 0.;
            let mut im = 0.;
            for (i, frame) in out
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .skip(rate as usize / 20)
            {
                let (s, c) = (std::f64::consts::TAU * i as f64 * hz / rate).sin_cos();
                re += f64::from(frame[0]) * c;
                im += f64::from(frame[0]) * s;
            }
            re * re + im * im
        };
        // At 1/7 the second string is an octave below the 220 Hz main string.
        // At the upper stop the four movable strings are two octaves above it.
        let low = render(1. / 7.);
        let high = render(1.);
        assert!(
            power(&low, 110.) > 10. * power(&high, 110.),
            "lower octave, {rate}"
        );
        let neighboring_semitone = power(&high, 830.61).max(power(&high, 932.33));
        assert!(
            power(&high, 880.) > 10. * neighboring_semitone,
            "upper chord, {rate}"
        );
    }
}

#[test]
fn original_eight_input_rings_unit_retains_the_string_model() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        input_channels: 1,
        output_channels: 2,
        sample_rate: 48000.,
        block_size: 16,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.rings")
        .unwrap();
    let unit = def
        .units
        .iter_mut()
        .find(|u| u.name == "EurorackResonatorVoice")
        .unwrap();
    unit.inputs.truncate(8);
    // The original model selector treated all values above 0.5 as the dispersive string.
    for (name, value) in [("model", 2.), ("input_excitation", 2.), ("input_strum", 8.)] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    host.add_synthdef(def);
    host.synth_new("eurorack.rings", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut input = [0.; 512];
    input[64] = 0.5;
    let mut actual = vec![0.; 1024];
    world.fill_duplex(&mut actual, 2, &input, 1);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
    let expected = render_at(
        "eurorack.rings",
        &[("model", 1.), ("input_strum", 8.)],
        &input,
        2,
        48000.,
        16,
    );
    assert_eq!(actual, expected);
}
