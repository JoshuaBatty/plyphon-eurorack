use super::collection::render_configured;

const RATE: usize = 31089;
const PROBES: [usize; 24] = [
    0, 63, 64, 68, 98, 205, 255, 310, 383, 520, 650, 690, 800, 1279, 1400, 1500, 1530, 1800, 2200,
    2870, 4096, 4352, 7200, 8191,
];

fn source(i: usize) -> [f32; 4] {
    let a = match i {
        0..64 => 2048,
        64..1280 => 24576,
        _ => 8192,
    };
    let b = if i < 1024 { -16384 } else { -6144 };
    let excite_a = match i {
        256..384 => 1025,
        1500..2200 => -30720,
        _ => 0,
    };
    let excite_b = match i {
        512..1024 => -16000,
        4096..7168 => 24576,
        _ => 0,
    };
    [a, b, excite_a, excite_b].map(|v| v as f32 / 32768.)
}

fn render_codes(rate: usize, block: usize, patch: &[i32]) -> Vec<[i32; 2]> {
    let input: Vec<_> = (0..(8192 * rate).div_ceil(RATE))
        .flat_map(|i| source(i * RATE / rate))
        .collect();
    let patch = [
        ("input_a", 2.),
        ("input_b", 3.),
        ("input_excite_a", 4.),
        ("input_excite_b", 5.),
        ("mode", patch[0] as f32),
        ("threshold", patch[1] as f32 / 65535.),
        ("amount", patch[2] as f32 / 65535.),
    ];
    let out = render_configured("eurorack.streams", &patch, &input, 4, 2, rate as f64, block);
    out.as_chunks::<2>()
        .0
        .iter()
        .zip(input.as_chunks::<4>().0)
        .map(|(out, input)| {
            std::array::from_fn(|ch| {
                let db = 20. * (out[ch] / input[ch]).log10();
                (32767. + db * (256. / 1.55)).round() as i32
            })
        })
        .collect()
}

#[test]
fn both_compressor_knees_and_sidechains_match_the_streams_gain_codes() {
    for row in include_str!("../reference/streams_compressor.txt").lines() {
        let values: Vec<i32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let out = render_codes(RATE, 32, &values[..3]);
        let reference = values[3..].as_chunks::<2>().0;
        assert_eq!(reference.len(), PROBES.len());
        for (i, sample) in PROBES.into_iter().zip(reference) {
            assert_eq!(out[i], *sample, "patch {:?}, frame {i}", &values[..3]);
        }
    }
}

#[test]
fn attack_and_release_follow_time_across_host_rates_and_blocks() {
    let patch = [4, 16384, 16384];
    let reference = render_codes(RATE, 16, &patch);
    assert_eq!(reference, render_codes(RATE, 128, &patch));
    // Below the detector rate, several ticks can read the same host sample.
    let slow = render_codes(16000, 16, &patch);
    for (i, codes) in slow[..32].iter().enumerate() {
        assert_eq!(*codes, reference[i * RATE / 16000]);
    }
    for (rate, block) in [(44100, 16), (48000, 64), (96000, 128)] {
        let out = render_codes(rate, block, &patch);
        for (i, codes) in reference.iter().enumerate() {
            assert_eq!(
                out[(i * rate).div_ceil(RATE)],
                *codes,
                "rate {rate}, sample {i}"
            );
        }
    }
}

fn excite_processors(i: usize, lane: usize) -> f32 {
    let offset = ((i + 37 * lane) % 1021) as i32;
    let code = match offset {
        0..141 => 28000,
        141..153 => -23000,
        153..447 => (offset - 153) * 98,
        _ if (2201..2901).contains(&i) => 30800,
        _ => 0,
    };
    code as f32 / 32768.
}

#[test]
fn excitation_processors_match_original_gain_and_cutoff() {
    const SAMPLES: [usize; 16] = [
        0, 1, 7, 31, 113, 139, 152, 194, 385, 955, 1020, 1100, 2444, 3691, 6149, 8191,
    ];
    let input: Vec<_> = (0..8192)
        .flat_map(|i| [excite_processors(i, 0), excite_processors(i, 1)])
        .collect();
    let rows: Vec<Vec<i32>> = include_str!("../reference/streams_processors.txt")
        .lines()
        .map(|line| {
            line.split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(rows.len(), 84);
    for lanes in rows.as_chunks::<2>().0 {
        let mode = lanes[0][0];
        for monitor in 1..=2 {
            let patch = [
                ("mode", mode as f32),
                ("shape", lanes[0][1] as f32 / 65535.),
                ("amount", lanes[0][2] as f32 / 65535.),
                ("shape_b", lanes[0][3] as f32 / 65535.),
                ("amount_b", lanes[0][4] as f32 / 65535.),
                ("link_times", lanes[0][5] as f32),
                ("input_excite_a", 2.),
                ("input_excite_b", 3.),
                ("monitor", monitor as f32),
            ];
            let out = render_configured("eurorack.streams", &patch, &input, 2, 2, RATE as f64, 32);
            let scale = if monitor == 1 { 32767. } else { 65535. };
            for (lane, row) in lanes.iter().enumerate() {
                assert_eq!(row[6], lane as i32);
                for (index, sample) in SAMPLES.into_iter().enumerate() {
                    assert_eq!(
                        (out[2 * sample + lane] * scale).round() as i32,
                        row[7 + 2 * index + monitor - 1],
                        "patch {:?} monitor {monitor} sample {sample}",
                        &row[..7]
                    );
                }
            }
        }
    }
}

#[test]
fn independent_channels_process_audio_across_host_rates_and_blocks() {
    for r in [44100., 48000., 96000.] {
        let input: Vec<_> = (0..16384)
            .flat_map(|i| {
                let wave = (i as f32 * std::f32::consts::TAU * 131. / r as f32).sin();
                [
                    wave * 0.6,
                    wave * -0.3,
                    excite_processors(i, 0),
                    excite_processors(i, 1),
                ]
            })
            .collect();
        for (a, b) in [(10., 5.), (7., 6.), (8., 9.)] {
            let patch = [
                ("mode", a),
                ("mode_b", b),
                ("input_a", 2.),
                ("input_b", 3.),
                ("input_excite_a", 4.),
                ("input_excite_b", 5.),
                ("amount_b", 1.),
                ("shape_b", 0.05),
            ];
            let left = render_configured("eurorack.streams", &patch, &input, 4, 2, r, 16);
            assert_eq!(
                left,
                render_configured("eurorack.streams", &patch, &input, 4, 2, r, 128)
            );
            for ch in 0..2 {
                assert!(left.as_chunks::<2>().0.iter().all(|v| v[ch].is_finite()));
                assert!(left.as_chunks::<2>().0.iter().any(|v| v[ch].abs() > 0.02));
            }
        }
    }
}

#[test]
fn short_gates_and_low_gaps_survive_between_control_ticks() {
    for mode in [5., 6., 7., 8.] {
        let gain = |excite: &dyn Fn(usize) -> f32| {
            let input: Vec<_> = (0..2048).map(excite).collect();
            render_configured(
                "eurorack.streams",
                &[
                    ("mode", mode),
                    ("monitor", 1.),
                    ("shape", 0.1),
                    ("input_excite_a", 2.),
                ],
                &input,
                1,
                2,
                (4 * RATE) as f64,
                32,
            )
        };
        let pulse = gain(&|i| f32::from(i == 1));
        assert_eq!(pulse, gain(&|i| f32::from(i == 4)));
        assert!(
            pulse.iter().any(|&x| x > 0.02),
            "missing short trigger in mode {mode}"
        );
        if mode == 7. {
            // The continuous photocell has no gate latch to retrigger.
            continue;
        }

        // The gate falls and rises between ticks 1024 and 1028.
        let gap = gain(&|i| f32::from(i != 1025));
        let held = gain(&|_| 1.);
        assert!(
            gap[2056..] != held[2056..],
            "missing retrigger in mode {mode}"
        );
        // A dip between the two thresholds keeps the gate latched.
        assert_eq!(held, gain(&|i| if i == 1025 { 0.3 } else { 1. }));
    }
}

#[test]
fn filter_controller_sweeps_the_program_audio_with_bipolar_excitation() {
    let input: Vec<_> = (0..8192)
        .flat_map(|i| {
            let wave = (i as f32 * std::f32::consts::TAU * 4000. / 48000.).sin();
            [wave, 1.]
        })
        .collect();
    let out = render_configured(
        "eurorack.streams",
        &[
            ("mode", 9.),
            ("shape", 0.5),
            ("amount", 0.),
            ("amount_b", 1.),
            ("input_a", 2.),
            ("input_b", 2.),
            ("input_excite_a", 3.),
            ("input_excite_b", 3.),
        ],
        &input,
        2,
        2,
        48000.,
        64,
    );
    let channels = out[8192..].as_chunks::<2>().0;
    let peak = |ch: usize| {
        channels
            .iter()
            .map(|frame| frame[ch].abs())
            .fold(0., f32::max)
    };
    assert!(
        peak(0) < 0.001 && peak(1) > 0.9,
        "closed {}, open {}",
        peak(0),
        peak(1)
    );
}

#[test]
fn switching_to_the_alternate_shape_keeps_the_excited_channels_running() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};

    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: RATE as f64,
        input_channels: 1,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(def, _, _)| def.name == "eurorack.streams")
        .unwrap();
    for (name, value) in [
        ("mode", 6.),
        ("mode_b", 7.),
        ("monitor", 1.),
        ("shape", 0.2),
        ("input_excite_a", 2.),
        ("input_excite_b", 2.),
    ] {
        let index = def.param_index(name).unwrap();
        def.params[index].default = value;
    }
    let modes = ["mode", "mode_b"].map(|name| def.param_index(name).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.streams", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut before = [0.; 8192];
    world.fill_duplex(&mut before, 2, &[0.9; 4096], 1);
    host.set_control(node, modes[0], 5.).unwrap();
    host.set_control(node, modes[1], 8.).unwrap();
    let mut after = [0.; 128];
    world.fill_duplex(&mut after, 2, &[0.; 64], 1);
    while let Some(e) = events.poll() {
        assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
    }
    for ch in 0..2 {
        assert!(
            before[8190 + ch] > 0.1 && after[ch] > 0.1,
            "channel {ch} lost its envelope"
        );
    }
}
