use super::collection::render_configured;

#[test]
fn marbles_gate_streams_match_all_seven_firmware_models() {
    // FNV-1a hashes of the three gate bits at each of 65536 samples, rendered
    // with TGenerator::Process and the fallback RandomGenerator at 32 kHz.
    // The internal pass uses +48 semitones (32 Hz). The external pass uses 1:1.
    let expected = [
        [
            0xb2c7b0f91da7ee41,
            0xfe7a04c8ae1da50d,
            0x6f124c5ef95b72f7,
            0x1e8aa9118256d6c1,
            0x9f4aea712fe44ccf,
            0x5098dd145708f5b9,
            0xa4fd6e0a6b70c318,
        ],
        [
            0x82edcf9b7503cee6,
            0xe15d85f076f11fa9,
            0x5e05d98723a0e380,
            0xd9a97015cc9bf376,
            0xf1888d86e051a031,
            0x8acc2b2195e3b2de,
            0x5d3d6e07db871028,
        ],
    ];
    let mut input = vec![0.0; 65536 * 2];
    for (i, frame) in input.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        frame[0] = f32::from(i % 1199 < 211);
        frame[1] = f32::from(i == 32768);
    }
    for (external, models) in expected.into_iter().enumerate() {
        for (m, reference) in models.into_iter().enumerate() {
            let model = m + 1;
            let out = render_configured(
                "eurorack.marbles",
                &[
                    ("rate", if external == 0 { 32.0 } else { 0.0 }),
                    ("input_reset", 7.0),
                    ("model", model as f32),
                    ("bias", 0.73),
                    ("seed", 42.0),
                    ("jitter", 0.31),
                    ("memory", 0.17),
                    ("length", 7.0),
                    ("width", 0.62),
                    ("width_variation", 0.43),
                ],
                &input,
                2,
                6,
                32000.0,
                64,
            );
            let mask = |s: &[f32; 6]| s[0] as u8 | (s[1] as u8) << 1 | (s[2] as u8) << 2;
            let hash = out
                .as_chunks::<6>()
                .0
                .iter()
                .map(mask)
                .fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                });
            assert_eq!(hash, reference, "external {external}, model {model}");
        }
    }
}

#[test]
fn grids_patterns_match_the_firmware_at_each_resolution() {
    // PatternGenerator::TickClock at 256 input edges. Reset just before
    // edge 109. Each byte contains the six physical output bits.
    let expected = [
        [
            [0x70b51cf551bccaed, 0x7b885059cd8654a8, 0xc734d174705bf761],
            [0x0433185a84011305, 0xc8e57f4ba1cc1800, 0xa080407fb73ab9f1],
        ],
        [
            [0xce7291c7d973b8fa, 0x01c0b4b1a46b1807, 0x099badbbdc8a7a23],
            [0x8502fc171002abc2, 0xec9a0b0abb1bd807, 0xaa1a7c44cb2b687b],
        ],
    ];
    let mut input = vec![0.0; 256 * 64 * 2];
    for (i, frame) in input.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        frame[0] = f32::from((5..13).contains(&(i % 64)));
        frame[1] = f32::from(i == 109 * 64 + 5);
    }
    for (mode, outputs) in expected.into_iter().enumerate() {
        for (clock, resolutions) in outputs.into_iter().enumerate() {
            for (res, reference) in resolutions.into_iter().enumerate() {
                let out = render_configured(
                    "eurorack.grids",
                    &[
                        ("resolution", (res + 1) as f32),
                        ("mode", mode as f32),
                        ("output_clock", clock as f32),
                        ("input_reset", 7.0),
                        ("gate_mode", 1.0),
                        ("x", 73.0 / 255.0),
                        ("y", 149.0 / 255.0),
                        ("chaos", 191.0 / 255.0),
                        ("kick", 134.0 / 255.0),
                        ("snare", 89.0 / 255.0),
                        ("hat", 205.0 / 255.0),
                        ("length1", 3.0),
                        ("length2", 5.0),
                        ("length3", 7.0),
                    ],
                    &input,
                    2,
                    6,
                    48000.0,
                    64,
                );
                let mut hash = 0xcbf29ce484222325u64;
                for step in out.as_chunks::<{ 64 * 6 }>().0 {
                    let hit = &step[5 * 6..6 * 6];
                    let mask = hit
                        .iter()
                        .enumerate()
                        .fold(0u8, |bits, (j, &g)| bits | (g as u8) << j);
                    hash = (hash ^ u64::from(mask)).wrapping_mul(0x100000001b3);
                    for (i, frame) in step.as_chunks::<6>().0.iter().enumerate() {
                        assert_eq!(frame, if (5..13).contains(&i) { hit } else { &[0.0; 6] });
                    }
                }
                assert_eq!(
                    hash, reference,
                    "mode {mode}, clock {clock}, resolution {res}"
                );
            }
        }
    }
}

#[test]
fn branches_draws_both_tosses_from_one_firmware_scan_and_samples_the_bias_on_the_edge() {
    let mut input = vec![0.0; 4096 * 4];
    for (i, frame) in input.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        frame[0] = f32::from(i % 31 < 9);
        frame[1] = f32::from(i % 43 < 15);
        frame[2] = if (i / 23) % 2 == 1 { 0.25 } else { -0.25 };
        frame[3] = if (i / 47) % 2 == 1 { 0.125 } else { -0.125 };
    }
    let out = render_configured(
        "eurorack.branches",
        &[
            ("input_gate_b", 5.0),
            ("input_bias_a", 6.0),
            ("input_bias_b", 7.0),
            ("toggle_b", 2.0),
            ("latch_b", 2.0),
        ],
        &input,
        4,
        4,
        44100.0,
        64,
    );
    // One 32-bit shift per scan, low word on channel one and high word on two.
    let hash = out
        .as_chunks::<4>()
        .0
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, frame| {
            let mask = frame
                .iter()
                .enumerate()
                .fold(0u8, |bits, (j, &g)| bits | (g as u8) << j);
            (hash ^ u64::from(mask)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(hash, 0x1aab33404c06ff2e);
}

#[test]
fn branches_can_normal_gate_two_to_one_and_override_its_latch() {
    let input: Vec<_> = (0..512)
        .map(|i| f32::from((6..19).contains(&(i % 73))))
        .collect();
    let out = render_configured(
        "eurorack.branches",
        &[
            ("bias_a", 0.0),
            ("bias_b", 1.0),
            ("toggle_b", 2.0),
            ("latch_b", 2.0),
            ("input_gate_b", 8.0),
            ("gate_b_source", 1.0),
        ],
        &input,
        1,
        4,
        96000.0,
        64,
    );
    let mut gate_one = false;
    let mut high = false;
    let mut route_b = false;
    for (&g, frame) in input.iter().zip(out.as_chunks::<4>().0.iter()) {
        if !gate_one && g > 0.0 {
            route_b = !route_b;
            high = true;
        }
        gate_one = g > 0.0;
        assert_eq!(
            frame,
            &[
                g,
                0.0,
                f32::from(high && !route_b),
                f32::from(high && route_b)
            ]
        );
    }
}

#[test]
fn grids_internal_clock_swings_paired_steps_and_triggers_for_a_millisecond() {
    for rate in [44100.0, 48000.0, 96000.0] {
        let clock = vec![0.0; rate as usize];
        let out = render_configured(
            "eurorack.grids",
            &[
                ("tempo", 120.0),
                ("resolution", 2.0),
                ("output_clock", 1.0),
                ("chaos", 1.0),
                ("swing", 1.0),
            ],
            &clock,
            1,
            6,
            rate,
            64,
        );
        let gates = out
            .as_chunks::<6>()
            .0
            .iter()
            .map(|frame| frame[4])
            .collect::<Vec<_>>();
        let rises = (1..gates.len())
            .filter(|&i| gates[i] > gates[i - 1])
            .collect::<Vec<_>>();
        assert!(rises.len() >= 8);
        let period = rate / 16.0;
        assert!((rises[0] as f64 - period).abs() <= 1.1);
        for (n, interval) in rises.windows(2).take(8).enumerate() {
            let swing = if n & 2 == 0 { 42.0 } else { -42.0 };
            let duration = (interval[1] - interval[0]) as f64;
            assert!((duration - period * (128.0 + swing) / 128.0).abs() < 1.1);
            assert_eq!(
                gates[interval[0]..interval[1]]
                    .iter()
                    .filter(|&&v| v != 0.0)
                    .count(),
                (rate * 0.001).round() as usize
            );
        }
    }
}

#[test]
fn marbles_divided_clock_carries_its_phase_into_the_audio_rate_range() {
    let input = (0..44032)
        .map(|i| {
            if i < 42000 {
                f32::from(i % 1000 < 200)
            } else {
                f32::from(i % 100 < 20)
            }
        })
        .collect::<Vec<_>>();
    let out = render_configured(
        "eurorack.marbles",
        &[("model", 1.0), ("clock_ratio", 1.0)],
        &input,
        1,
        6,
        32000.0,
        64,
    );
    assert_eq!(out[42300 * 6 + 1], 0.0);
}

#[test]
fn original_twelve_input_grids_unit_wraps_at_the_old_length_before_an_edit() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        input_channels: 1,
        output_channels: 6,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.grids")
        .unwrap();
    def.units
        .iter_mut()
        .find(|u| u.name == "EurorackDrumMap")
        .unwrap()
        .inputs
        .truncate(12);
    let length = def.param_index("length1").unwrap();
    for (name, value) in [
        ("mode", 1.0),
        ("input_clock", 6.0),
        ("input_reset", 7.0),
        ("length1", 1.0),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.grids", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut input = [0.0; 64];
    input[7] = 1.0;
    let mut out = [0.0; 64 * 6];
    world.fill_duplex(&mut out, 6, &input, 1);
    assert_eq!(out[7 * 6 + 3], 1.0);
    host.set_control(node, length, 4.0).unwrap();
    world.fill_duplex(&mut out, 6, &input, 1);
    assert_eq!(out[7 * 6 + 3], 1.0);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
}
