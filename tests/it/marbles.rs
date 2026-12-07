use super::collection::render_configured;

#[test]
fn xy_outputs_follow_upstream_phases_distributions_registers_and_scales() {
    let fixture = include_str!("../reference/marbles_xy.txt");
    let mut input = Vec::new();
    for i in 0..32768 {
        input.extend([
            f32::from(i % 777 < 90),
            f32::from(i == 16000),
            ((i / 4000) % 5) as f32 * 5.0 - 11.0,
        ]);
    }
    for scenario in 0..8 {
        let (memory, deja_vu) = match scenario {
            3 => (0.17, 2.0),
            4 => (0.88, 1.0),
            _ => (0.17, 0.0),
        };
        let params = [
            ("model", 2.0),
            ("rate", 32.0),
            ("seed", 42.0),
            ("jitter", 0.25),
            ("bias", 0.47),
            ("length", 7.0),
            ("memory", memory),
            ("input_reset", 9.0),
            ("input_register", 10.0),
            ("xy_mode", (scenario % 3 + 1) as f32),
            ("range_x", (scenario % 3) as f32),
            ("clock_x", [0., 1., 2., 3., 4., 2., 2., 2.][scenario]),
            ("register_x", f32::from(scenario >= 5)),
            ("spread", 0.71),
            ("bias_x", 0.32),
            (
                "steps_x",
                match scenario {
                    0 => 0.11,
                    4 => 0.5,
                    _ => 0.83,
                },
            ),
            ("deja_vu_x", deja_vu),
            ("scale", (scenario % 6) as f32),
            ("bias_y", 0.65),
            ("spread_y", 0.59),
            ("steps_y", if scenario % 2 == 1 { 0.15 } else { 0.89 }),
            ("ratio_y", if scenario % 2 == 1 { 10.0 } else { 7.0 }),
            ("xy_units", 1.0),
            ("out_y", 7.0),
        ];
        let out = render_configured("eurorack.marbles", &params, &input, 3, 8, 32000.0, 64);
        let mut count = 0;
        for line in fixture.lines() {
            let mut cols = line.split_whitespace();
            if cols.next().unwrap().parse::<usize>().unwrap() != scenario {
                continue;
            }
            let i: usize = cols.next().unwrap().parse().unwrap();
            for lane in [3, 4, 5, 7] {
                let expected: f32 = cols.next().unwrap().parse().unwrap();
                let actual = out[8 * i + lane];
                assert!(
                    (actual - expected).abs() < 0.00012,
                    "scenario {scenario} frame {i} lane {lane}: {actual} vs {expected}"
                );
            }
            count += 1;
        }
        assert_eq!(count, 26);
        assert!(out.as_chunks::<8>().0.iter().all(|frame| frame[6] == 0.0));
    }
}

#[test]
fn host_notes_and_audio_streams_learn_weighted_scales() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};

    for (rate, block, stream) in [
        (44100., 16, false),
        (48000., 64, true),
        (96000., 128, false),
    ] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: rate,
            block_size: block,
            input_channels: 2,
            output_channels: 8,
            ..Default::default()
        });
        register(host.registry_mut());
        let mut def = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.marbles")
            .unwrap()
            .0;
        for (name, value) in [
            ("out_y", -1.0),
            ("xy_mode", 1.0),
            ("clock_x", 2.0),
            ("scale", 6.0),
            ("scale_edit", 1.0),
            ("xy_units", 1.0),
            ("spread", 0.0),
            ("rate", 32.0),
            ("register_x", 1.0),
            ("input_learn_note", if stream { 8.0 } else { -1.0 }),
            ("input_learn_gate", if stream { 9.0 } else { -1.0 }),
        ] {
            let index = def.param_index(name).unwrap();
            def.params[index].default = value;
        }
        let [learn_note, gate, edit, note, steps, scale, bus] = [
            "learn_note",
            "learn_gate",
            "scale_edit",
            "register_note",
            "steps_x",
            "scale",
            "out_y",
        ]
        .map(|s| def.param_index(s).unwrap());
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.marbles", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();

        // A second patch owns bus 6 for this entire render.
        let mut shades = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.shades")
            .unwrap()
            .0;
        for (name, value) in [
            ("source_a", 1.0),
            ("gain_a", 0.25),
            ("break_a", 1.0),
            ("out", 6.0),
        ] {
            let index = shades.param_index(name).unwrap();
            shades.params[index].default = value;
        }
        host.add_synthdef(shades);
        host.synth_new("eurorack.shades", ROOT_GROUP_ID, AddAction::Head)
            .unwrap();
        let mut input = vec![0.0; block * 2];
        let mut output = vec![0.0; block * 8];
        let mut render = |pitch: f32, high: bool, blocks: usize| {
            for frame in input.as_chunks_mut::<2>().0 {
                *frame = [pitch, f32::from(high)];
            }
            for _ in 0..blocks {
                world.fill_duplex(&mut output, 8, &input, 2);
            }
            let frame = *output.as_chunks::<8>().0.last().unwrap();
            assert_eq!(frame[6], 0.25);
            frame
        };
        let notes = [0.12, 4.4, 7.9, 12.0, 11.95, 4.5, -11.8, 4.45, -0.12];
        for (i, pitch) in notes.into_iter().enumerate() {
            // Change the playback scale while recording. The destination is latched at entry.
            if i == 3 {
                host.set_control(node, scale, 3.0).unwrap();
            }
            if !stream {
                host.set_control(node, learn_note, pitch).unwrap();
                host.set_control(node, gate, 1.0).unwrap();
            }
            let monitored = render(pitch, true, 2);
            assert!((monitored[3] - pitch).abs() < 0.00001);
            assert_eq!(monitored[7], 0.0);
            if i != notes.len() - 1 {
                if !stream {
                    host.set_control(node, gate, 0.0).unwrap();
                }
                render(pitch, false, 1);
            }
        }
        // Stopping while a note is held accepts it once.
        host.set_control(node, edit, 0.0).unwrap();
        host.set_control(node, scale, 6.0).unwrap();
        host.set_control(node, bus, 7.0).unwrap();
        let settle = (rate / 32.0 / block as f64).ceil() as usize * 2 + 2;
        for row in include_str!("../reference/marbles_learn.txt").lines() {
            let mut fields = row.split_whitespace().map(|s| s.parse::<f32>().unwrap());
            let amount = fields.next().unwrap();
            let pitch = fields.next().unwrap();
            let expected = fields.next().unwrap();
            host.set_control(node, steps, amount).unwrap();
            host.set_control(node, note, pitch).unwrap();
            let frame = render(0.0, false, settle);
            assert!(
                (frame[3] - expected).abs() < 0.00012,
                "rate {rate} stream {stream} steps {amount} pitch {pitch}: {} vs {expected}",
                frame[3]
            );
        }
        // An incomplete new recording leaves the learned scale intact.
        host.set_control(node, edit, 1.0).unwrap();
        render(0.0, false, 1);
        host.set_control(node, edit, 0.0).unwrap();
        let expected = render(0.0, false, settle)[3];
        assert!((expected - 12.03).abs() < 0.00012);
        host.set_control(node, edit, 2.0).unwrap();
        let restored = render(0.0, false, settle)[3];
        assert!((restored - 12.0).abs() < 0.00012);
        if stream {
            // This repeat count used to round the most frequent note's weight below 255.
            let repetitions = 65_795;
            host.set_control(node, edit, 1.0).unwrap();
            host.set_control(node, steps, 1.0).unwrap();
            host.set_control(node, note, 4.0).unwrap();
            for start in (0..2 * (repetitions + 1)).step_by(block) {
                for (i, frame) in input.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let sample = start + i;
                    let pitch = if sample < 2 * repetitions { 0.0 } else { 4.0 };
                    let gate = sample <= 2 * repetitions && sample % 2 == 0;
                    *frame = [pitch, f32::from(gate)];
                }
                world.fill_duplex(&mut output, 8, &input, 2);
            }
            host.set_control(node, edit, 0.0).unwrap();
            input.fill(0.0);
            for _ in 0..settle {
                world.fill_duplex(&mut output, 8, &input, 2);
            }
            assert!(output.as_chunks::<8>().0.last().unwrap()[3].abs() < 0.00012);
        }
        while let Some(event) = events.poll() {
            assert!(
                !matches!(event, plyphon::Event::SynthFailed { .. }),
                "{event:?}"
            );
        }
    }
}

#[test]
fn external_register_and_divided_y_are_independent_of_host_block_size() {
    for rate in [44100.0, 48000.0, 96000.0] {
        let mut input = Vec::new();
        for i in 0..24576 {
            let clock = i % 337 < 41;
            let note = ((i / 337) % 17) as f32 - 8.0 + (i % 337).min(35) as f32 / 80.0;
            input.extend([f32::from(clock), note]);
        }
        let params = [
            ("xy_mode", 3.0),
            ("clock_x", 4.0),
            ("register_x", 1.0),
            ("input_register", 9.0),
            ("steps_x", 0.13),
            ("steps_y", 0.21),
            ("ratio_y", 10.0),
            ("out_y", 7.0),
            ("spread", 0.77),
            ("bias_x", 0.33),
        ];
        let a = render_configured("eurorack.marbles", &params, &input, 2, 8, rate, 16);
        let b = render_configured("eurorack.marbles", &params, &input, 2, 8, rate, 128);
        assert_eq!(a, b);
        for lane in [3, 4, 5, 7] {
            let mut peak = 0.0_f32;
            for frame in a.as_chunks::<8>().0 {
                assert!(frame[lane].is_finite());
                peak = peak.max(frame[lane].abs());
            }
            assert!(peak > 0.02, "rate {rate} lane {lane} peak {peak}");
        }
    }
}
