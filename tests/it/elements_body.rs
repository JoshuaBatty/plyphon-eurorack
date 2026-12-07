use super::collection::render_at;

#[test]
fn elements_modal_body_and_space_match_the_original_external_input() {
    for row in include_str!("../reference/elements_body.txt").lines() {
        let mut fields = row.split_whitespace();
        let n: usize = fields.next().unwrap().parse().unwrap();
        let mut input = [0.; 24576];
        input[99] = 0.5;
        input[4097] = -0.35;
        let knobs = [
            ("voice", 1.),
            ("frequency", 220.),
            ("input_gate", 8.),
            ("bow", 0.),
            ("blow", 0.),
            ("strike", 0.),
            ("geometry", if n > 1 { 0.73 } else { 0.28 }),
            ("damping", 0.54),
            ("position", 0.32),
            ("brightness", 0.62),
            ("space", [0.03, 0.48, 0.99, 1.8][n]),
        ];
        let out = render_at("eurorack.elements", &knobs, &input, 2, 32000., 16);
        for i in [99, 112, 205, 317, 1541, 4191, 7209, 10523, 17231, 23909] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                assert!(
                    (out[i * 2 + lane] - expected).abs() < 0.0001,
                    "space {n} frame {i} lane {lane}: {} vs {expected}",
                    out[i * 2 + lane]
                );
            }
        }
        for rate in [44100., 96000.] {
            let a = render_at("eurorack.elements", &knobs, &input, 2, rate, 16);
            assert_eq!(
                a,
                render_at("eurorack.elements", &knobs, &input, 2, rate, 128)
            );
            assert!(a.iter().any(|v| v.abs() > 0.001));
        }
    }
}

#[test]
fn elements_bow_air_and_strike_sources_match_original_stereo_voice() {
    use super::collection::render_configured;
    for (n, row) in include_str!("../reference/elements_sources.txt")
        .lines()
        .enumerate()
    {
        let model = [1., 1., 1., 4., 1., 2., 3., 4., 0.][n];
        let knobs = [
            ("voice", 1.),
            ("frequency", 220.),
            ("input_gate", 2.),
            ("input_external", 3.),
            ("input_blow", 4.),
            ("bow", if n == 0 || n == 7 { 0.85 } else { 0. }),
            (
                "blow",
                if n == 1 {
                    0.48
                } else if n == 2 || n == 7 {
                    0.96
                } else {
                    0.
                },
            ),
            (
                "strike",
                if n < 3 {
                    0.
                } else if n == 8 {
                    0.64
                } else {
                    0.94
                },
            ),
            ("strike_model", model),
            ("strike_shape", if n == 7 { 0.875 } else { 0.25 }),
            ("strike_timbre", 0.625),
            ("strike_signature", 0.375),
            ("envelope_shape", if n == 7 { 0.25 } else { 1. }),
            ("bow_timbre", 0.7),
            ("blow_shape", 0.75),
            ("blow_timbre", 0.625),
            ("strength", if n == 7 { 0.8 } else { 0.5 }),
            ("geometry", 0.28),
            ("damping", 0.54),
            ("position", 0.32),
            ("brightness", 0.62),
            ("space", if n == 7 { 0.95 } else { 0.03 }),
        ];
        let input: Vec<_> = (0..6144)
            .flat_map(|i| {
                [
                    f32::from((96..1024).contains(&i) || (1536..4608).contains(&i)),
                    if n == 7 && i == 631 { -0.35 } else { 0. },
                    if n == 7 && i == 257 { 0.4 } else { 0. },
                ]
            })
            .collect();
        let actual = render_configured("eurorack.elements", &knobs, &input, 3, 2, 32000., 16);
        let mut expected = row
            .split_whitespace()
            .skip(1)
            .map(|v| v.parse::<f32>().unwrap());
        for i in [
            3, 99, 107, 156, 327, 819, 1132, 1511, 1540, 1679, 2557, 4129, 5923,
        ] {
            for lane in 0..2 {
                let want = expected.next().unwrap();
                assert!(
                    (actual[i * 2 + lane] - want).abs() < 0.00004,
                    "case {n} frame {i} lane {lane}: {} vs {want}",
                    actual[i * 2 + lane]
                );
            }
        }
        assert!(expected.next().is_none());
        if n == 7 {
            for rate in [44100., 48000., 96000.] {
                let out = render_configured("eurorack.elements", &knobs, &input, 3, 2, rate, 16);
                assert_eq!(
                    out,
                    render_configured("eurorack.elements", &knobs, &input, 3, 2, rate, 128)
                );
                assert!(out.iter().all(|v| v.is_finite()) && out.iter().any(|v| v.abs() > 0.1));
            }
        }
    }
}

#[test]
fn elements_native_mallet_retains_a_host_sample_trigger() {
    let mut input = [0.; 1536];
    input[101] = 1.;
    let knobs = [
        ("voice", 1.),
        ("input_external", 6.),
        ("bow", 0.),
        ("blow", 0.),
        ("strike_model", 1.),
        ("strike", 1.),
    ];
    let output = render_at("eurorack.elements", &knobs, &input, 2, 96000., 16);
    assert!(output[..202].iter().all(|x| *x == 0.));
    assert!(output[202..].iter().any(|x| x.abs() > 0.001));
    assert_eq!(
        output,
        render_at("eurorack.elements", &knobs, &input, 2, 96000., 128)
    );
}

#[test]
fn elements_string_and_sympathetic_pickups_match_the_original() {
    for row in include_str!("../reference/elements_strings.txt").lines() {
        let mut fields = row.split_whitespace();
        let n: usize = fields.next().unwrap().parse().unwrap();
        let mut input = [0.; 24576];
        input[99] = 0.5;
        input[4097] = -0.35;
        let knobs = [
            ("voice", if n < 4 { 2. } else { 3. }),
            ("frequency", 220.),
            ("input_gate", 8.),
            ("bow", 0.),
            ("blow", 0.),
            ("strike", 0.),
            ("strike_model", 1.),
            ("geometry", (n % 4) as f32 * 0.29 + 0.05),
            ("damping", 0.54),
            ("position", 0.32),
            ("brightness", 0.62),
            ("space", [0.03, 0.48, 0.99, 1.8][n % 4]),
        ];
        let out = render_at("eurorack.elements", &knobs, &input, 2, 32000., 16);
        for i in [99, 112, 205, 317, 1541, 4191, 7209, 10523, 17231, 23909] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                assert!(
                    (out[i * 2 + lane] - expected).abs() < 0.0001,
                    "space {n} frame {i} lane {lane}: {} vs {expected}",
                    out[i * 2 + lane]
                );
            }
        }
        for rate in [44100., 96000.] {
            let a = render_at("eurorack.elements", &knobs, &input, 2, rate, 16);
            assert_eq!(
                a,
                render_at("eurorack.elements", &knobs, &input, 2, rate, 128)
            );
            assert!(a.iter().any(|v| v.abs() > 0.001));
        }
    }
}
