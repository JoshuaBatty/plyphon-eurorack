use super::collection::render_at;

#[test]
fn recorded_and_buffered_phrases_match_ties_slides_transposition_and_overdub() {
    use plyphon::{AddAction, Buffer, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    for buffered in [false, true] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            block_size: 16,
            sample_rate: 48000.,
            input_channels: 5,
            output_channels: 8,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(def, _, _)| def.name == "eurorack.yarns")
            .unwrap();
        let [note, record, playback, slide, velocity] = [
            "note_a",
            "record_mode",
            "playback",
            "record_slide",
            "record_velocity",
        ]
        .map(|name| def.param_index(name).unwrap());
        for (name, value) in [
            ("input_gate_a", 8.),
            ("input_gate_b", 12.),
            ("input_gate_c", 12.),
            ("input_gate_d", 12.),
            ("input_clock", 9.),
            ("input_record_rest", 10.),
            ("input_record_tie", 11.),
            ("reference", 0.),
            ("gate_ticks", 1.),
            ("clock_division", 9.),
            ("phrase_velocity_b", 1.),
            ("phrase_buffer", if buffered { 5. } else { -1. }),
        ] {
            let i = def.param_index(name).unwrap();
            def.params[i].default = value;
        }
        if buffered {
            let steps = vec![128., 0., 60., 80., 129., 0., 67., 218., 54., 78.];
            host.buffer_set(5, Box::new(Buffer::from_interleaved(steps, 2, 1.)))
                .unwrap();
        }
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.yarns", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut block = |key: bool, pulse: Option<usize>| {
            let mut input = [0.; 16 * 5];
            for frame in input.as_chunks_mut::<5>().0 {
                frame[0] = f32::from(key);
            }
            if let Some(bus) = pulse {
                input[5 * 5 + bus] = 1.;
            }
            let mut out = [0.; 16 * 8];
            world.fill_duplex(&mut out, 8, &input, 5);
            out.as_chunks::<8>().0[5]
        };
        if !buffered {
            host.set_control(node, record, 1.).unwrap();
            block(false, Some(2));
            host.set_control(node, velocity, 80.).unwrap();
            block(true, None);
            block(false, Some(3));
            host.set_control(node, slide, 1.).unwrap();
            host.set_control(node, note, 67.).unwrap();
            host.set_control(node, velocity, 90.).unwrap();
            block(true, None);
            block(false, None);
            host.set_control(node, slide, 0.).unwrap();
            host.set_control(node, note, 54.).unwrap();
            host.set_control(node, velocity, 78.).unwrap();
            block(true, None);
            block(false, None);
            host.set_control(node, record, 0.).unwrap();
        }
        host.set_control(node, playback, 2.).unwrap();
        for line in include_str!("../reference/yarns_phrase.txt").lines() {
            let values: Vec<u32> = line
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            let [tick, pitch, gate, vel] = values[..] else {
                panic!("invalid reference")
            };
            if tick == 24 {
                host.set_control(node, note, 127.).unwrap();
            }
            if tick == 49 {
                host.set_control(node, note, 0.).unwrap();
            }
            if tick == 72 {
                if buffered {
                    host.buffer_set_sample(5, 0, 129.).unwrap();
                    host.buffer_set_sample(5, 2, 69.).unwrap();
                    host.buffer_set_sample(5, 3, 87.).unwrap();
                } else {
                    host.set_control(node, record, 2.).unwrap();
                    block(false, Some(3));
                    host.set_control(node, note, 69.).unwrap();
                    host.set_control(node, velocity, 7.).unwrap();
                    block(true, None);
                    block(false, None);
                    host.set_control(node, record, 0.).unwrap();
                }
            }
            let frame = block((24..63).contains(&tick), Some(1));
            assert_eq!(
                [
                    (frame[0] * 12.).round() as u32,
                    frame[1] as u32,
                    (frame[2] * 127.).round() as u32
                ],
                [pitch, gate, vel],
                "tick {tick}, buffer {buffered}"
            );
        }
        if buffered {
            for data in [vec![0.; 130], vec![f32::NAN; 2], vec![0.5; 2]] {
                host.buffer_set(5, Box::new(Buffer::from_interleaved(data, 2, 1.)))
                    .unwrap();
                for _ in 0..3 {
                    block(false, Some(1));
                }
                assert_eq!(block(false, None)[1], 0.);
            }
            host.buffer_free(5).unwrap();
            assert_eq!(block(false, Some(1))[1], 0.);
        }
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
    }
}

#[test]
fn clocked_arpeggios_match_generated_note_and_gate_events() {
    let mut inputs = Vec::new();
    for tick in 0..192 {
        for sample in 0..9 {
            inputs.extend([
                1.,
                f32::from(!(44..56).contains(&tick)),
                1.,
                0.,
                f32::from(sample == 2),
                f32::from(tick == 96 && sample == 2),
            ]);
        }
    }
    for line in include_str!("../reference/yarns_part.txt").lines() {
        let (case, expected) = line.split_once(' ').unwrap();
        let n: u32 = case.parse().unwrap();
        let patch = [
            ("playback", 1.),
            ("reference", 0.),
            ("note_a", 67.),
            ("note_b", 60.),
            ("note_c", 64.),
            ("input_gate_a", 8.),
            ("input_gate_b", 9.),
            ("input_gate_c", 10.),
            ("input_gate_d", 11.),
            ("input_clock", 12.),
            ("input_reset", 13.),
            ("clock_division", 9.),
            ("gate_ticks", 2.),
            ("arp_direction", (n % 6) as f32),
            ("arp_pattern", (n % 22) as f32),
            ("arp_octaves", (1 + n % 4) as f32),
            (
                "euclidean_length",
                if n >= 22 { (n - 17) as f32 } else { 0. },
            ),
            ("euclidean_fill", 4.),
            ("euclidean_rotate", 2.),
        ];
        let output = super::collection::render_configured(
            "eurorack.yarns",
            &patch,
            &inputs,
            6,
            8,
            48000.,
            16,
        );
        let mut hash = 2166136261u32;
        for tick in 0..192 {
            let at = (tick * 9 + 2) * 8;
            for lane in 0..4 {
                let code = if output[at + 2 * lane + 1] > 0. {
                    (output[at + 2 * lane] * 12.).round() as u32 + 1
                } else {
                    0
                };
                hash = (hash ^ code).wrapping_mul(16777619);
            }
        }
        assert_eq!(hash, expected.parse::<u32>().unwrap(), "case {n}");
    }
}

#[test]
fn adaptive_tuning_tracks_held_and_released_notes_across_four_lanes() {
    let mut gates = Vec::new();
    for step in 0..48 {
        let mask = (step * 11) ^ (step >> 2);
        for _ in 0..37 {
            for lane in 0..4 {
                gates.push(f32::from(mask & (1 << lane) != 0));
            }
        }
    }
    let patch = [
        ("adaptive_tuning", 1.),
        ("reference", 0.),
        ("note_d", 71.),
        ("input_gate_a", 8.),
        ("input_gate_b", 9.),
        ("input_gate_c", 10.),
        ("input_gate_d", 11.),
    ];
    for (rate, block) in [(48_000., 16), (96_000., 64)] {
        let out = super::collection::render_configured(
            "eurorack.yarns",
            &patch,
            &gates,
            4,
            8,
            rate,
            block,
        );
        for line in include_str!("../reference/yarns_tuning.txt").lines() {
            let values: Vec<usize> = line
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            let [step, lane, tuned] = values[..] else {
                panic!("invalid reference")
            };
            let frame = &out[step * 37 * 8..];
            assert_eq!(
                (frame[lane * 2] * (12. * 128.)).round() as usize,
                tuned,
                "step {step}, lane {lane}"
            );
            assert_eq!(frame[lane * 2 + 1], 1.);
        }
    }
}

#[test]
fn pitched_shapes_and_gated_phase_match_the_original_oscillator() {
    // Each hash covers 4096 consecutive factory-calibrated DAC words, generated
    // independently by the original oscillator in tests/reference/yarns_voice.cc.
    let references = [
        [
            0x274ec9b2, 0x64657f04, 0xf94845d6, 0x588a16e8, 0xe1415d42, 0x32113496, 0x4e273a3e,
            0x31df0db9, 0x56ca32f8, 0xc911c881,
        ],
        [
            0x8721e83f, 0x67a7186e, 0xd7cf4ca9, 0x6b462f48, 0xe3cc93af, 0xde0bca4d, 0x312138b9,
            0x1f5d2568, 0x34acdfa6, 0xae447778,
        ],
        [
            0x99e774d4, 0x18f5fd06, 0x7bb056e7, 0x6deb37e9, 0x5bccea95, 0xfc872c68, 0x74ed3486,
            0x701ae76c, 0xf86e31d7, 0xc3282873,
        ],
        [
            0xfc41bfea, 0x5de97820, 0xb0374520, 0x0b1fcb14, 0xf16a5a6e, 0x54e31add, 0x23f2f5f5,
            0x7c6bac5e, 0x9901bc10, 0xebdb1019,
        ],
    ];
    let mut gates = [0.; 4096];
    gates[64..1408].fill(1.);
    gates[2048..].fill(1.);
    for mode in 1..=10 {
        let params = [
            ("note_a", 36.),
            ("note_b", 69. + 7. / 128.),
            ("note_c", 113. + 15. / 128.),
            ("note_d", 127.),
            ("mode_a", mode as f32),
            ("mode_b", mode as f32),
            ("mode_c", mode as f32),
            ("mode_d", mode as f32),
        ];
        let out = render_at("eurorack.yarns", &params, &gates, 8, 48_000., 64);
        for (lane, expected) in references.iter().enumerate() {
            let mut hash = 2166136261u32;
            for (i, frame) in out.as_chunks::<8>().0.iter().enumerate() {
                let pcm = (frame[2 * lane] * 32768.) as i32;
                let code = 39187 - ((25665 * pcm) >> 16);
                hash = (hash ^ u32::from(code as u16)).wrapping_mul(16777619);
                assert_eq!(frame[2 * lane + 1], gates[i]);
            }
            assert_eq!(hash, expected[mode - 1], "mode {mode}, lane {lane}");
        }
    }
}

#[test]
fn native_pitch_clock_survives_host_rate_and_block_changes() {
    let patch = [
        ("mode_a", 1.),
        ("mode_b", 7.),
        ("mode_c", 3.),
        ("mode_d", 10.),
    ];
    let native = render_at("eurorack.yarns", &patch, &[1.; 16384], 8, 48_000., 16);
    for rate in [44_100u32, 96_000] {
        let small = render_at(
            "eurorack.yarns",
            &patch,
            &[1.; 8192],
            8,
            f64::from(rate),
            16,
        );
        let large = render_at(
            "eurorack.yarns",
            &patch,
            &[1.; 8192],
            8,
            f64::from(rate),
            128,
        );
        assert_eq!(small, large);
        for (i, frame) in small.as_chunks::<8>().0.iter().enumerate() {
            let ticks = (i as u64 + 1) * 48_000 / u64::from(rate);
            for channel in [0, 2, 4, 6] {
                let expected = if ticks == 0 {
                    0.
                } else {
                    native[(ticks as usize - 1) * 8 + channel]
                };
                assert_eq!(
                    frame[channel], expected,
                    "{rate} Hz, frame {i}, channel {channel}"
                );
            }
        }
    }
}

#[test]
fn cv_reference_and_bend_coexist_with_an_absolute_audio_lane() {
    let render = |note, reference, bend| {
        render_at(
            "eurorack.yarns",
            &[
                ("mode_b", 5.),
                ("reference", reference),
                ("bend", bend),
                ("note_a", 127.),
                ("note_b", note),
            ],
            &[0.; 512],
            8,
            48_000.,
            64,
        )
    };
    let bent = render(57., 0., 24.);
    let direct = render(81., 60., 0.);
    for (a, b) in bent
        .as_chunks::<8>()
        .0
        .iter()
        .zip(direct.as_chunks::<8>().0)
    {
        assert_eq!(a[0], 151. / 12.);
        assert_eq!(b[0], 67. / 12.);
        assert_eq!(a[2], b[2]); // Both audio lanes play MIDI note 81.
    }
}

#[test]
fn a_live_bend_glides_the_oscillator_alongside_pitch_cv() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        input_channels: 1,
        output_channels: 8,
        sample_rate: 48_000.,
        block_size: 64,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(def, _, _)| def.name == "eurorack.yarns")
        .unwrap();
    for (name, value) in [
        ("note_a", 69.),
        ("note_b", 69.),
        ("mode_b", 5.),
        ("reference", 69.),
        ("glide", 0.3),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    let bend = def.param_index("bend").unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.yarns", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    world.fill_duplex(&mut [0.; 512], 8, &[0.; 64], 1);
    host.set_control(node, bend, 12.).unwrap();
    let mut out = vec![0.; 8192 * 8];
    world.fill_duplex(&mut out, 8, &[0.; 8192], 1);
    while let Some(e) = events.poll() {
        assert!(!matches!(e, plyphon::Event::SynthFailed { .. }));
    }
    let frames = out.as_chunks::<8>().0;
    let crossings = |frames: &[[f32; 8]]| {
        frames
            .windows(2)
            .filter(|pair| pair[0][2] <= 0. && pair[1][2] > 0.)
            .count()
    };
    // The one-octave bend moves from 440 Hz toward 880 Hz over successive blocks.
    assert!(frames[127][0] > 0. && frames[127][0] < 0.2 && frames[8191][0] > 0.95);
    assert!((18..=29).contains(&crossings(&frames[..2048])));
    assert!((34..=39).contains(&crossings(&frames[6144..])));
}
