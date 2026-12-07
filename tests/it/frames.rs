use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn frames_definition() -> plyphon::SynthDef {
    plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(def, _, _)| def.name == "eurorack.frames")
        .unwrap()
        .0
}

#[test]
fn frames_lane_curves_follow_the_keyframer_in_both_directions() {
    let reference = include_str!("../reference/frames_curves.txt");
    for (rate, block) in [(44100., 16), (48000., 64), (96000., 128)] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: rate,
            block_size: block,
            input_channels: 1,
            output_channels: 5,
            ..Default::default()
        });
        register(host.registry_mut());
        let mut def = frames_definition();
        let position = def.param_index("frame").unwrap();
        let curves =
            ["curve_a", "curve_b", "curve_c", "curve_d"].map(|p| def.param_index(p).unwrap());
        for (lane, suffix) in ["a", "b", "c", "d"].into_iter().enumerate() {
            let (from, to) = [(2000., 60000.), (61000., 1234.), (0., 65535.), (65535., 0.)][lane];
            for (name, value) in [
                ("start", from / 65535.),
                ("end", to / 65535.),
                ("input", 5.),
            ] {
                let index = def.param_index(&format!("{name}_{suffix}")).unwrap();
                def.params[index].default = value;
            }
        }
        let offset = def.param_index("offset").unwrap();
        def.params[offset].default = 1.;
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let input = vec![0.; block];
        let mut output = vec![0.; 5 * block];
        for first in 0..6 {
            let selected = [first, first, (first + 1) % 6, (first + 1) % 6];
            for (index, curve) in curves.into_iter().zip(selected) {
                host.set_control(node, index, curve as f32).unwrap();
            }
            for row in reference.lines() {
                let values: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
                host.set_control(node, position, values[0] / 65536.)
                    .unwrap();
                world.fill_duplex(&mut output, 5, &input, 1);
                // Give the graph's control-rate gain ramp time to settle.
                world.fill_duplex(&mut output, 5, &input, 1);
                let last = output.last_chunk::<5>().unwrap();
                for (lane, curve) in selected.into_iter().enumerate() {
                    let actual = last[lane] * 65535.;
                    let expected = values[1 + 4 * curve + lane];
                    // Step reaches the exact stored endpoint. Linear keeps its full
                    // floating-point position. Table interpolation returns the original
                    // integer gain to within f32 conversion precision.
                    let tolerance = if curve < 2 { 2.01 } else { 0.005 };
                    assert!(
                        (actual - expected).abs() < tolerance,
                        "{rate} Hz, frame {}, lane {lane}, curve {curve}: {actual} vs {expected}",
                        values[0]
                    );
                }
                assert!((last[4] - last[..4].iter().sum::<f32>()).abs() < 0.000001);
            }
        }
        while let Some(e) = events.poll() {
            assert!(!matches!(e, plyphon::Event::SynthFailed { .. }));
        }
    }
}

#[test]
fn frames_linear_edit_ramps_match_the_direct_graph_sample_for_sample() {
    use plyphon::synthdef::InputRef;

    let def = frames_definition();
    let mut direct = def.clone();
    let curves = direct
        .units
        .iter()
        .position(|u| u.name == "EurorackFrameCurves")
        .unwrap();
    let linear = direct.units[curves].inputs[13..17].to_vec();
    // Compare with the original wiring from each floating-point gain to its mixer.
    for unit in &mut direct.units[curves + 1..] {
        for input in &mut unit.inputs {
            if let InputRef::Unit { unit, output } = *input {
                if unit as usize == curves {
                    *input = linear[output as usize];
                }
            }
        }
    }
    let render = |mut def: plyphon::SynthDef| {
        let (mut host, _events, mut world) = plyphon::engine(Options {
            input_channels: 4,
            output_channels: 5,
            block_size: 64,
            ..Default::default()
        });
        register(host.registry_mut());
        for (lane, name) in ["input_a", "input_b", "input_c", "input_d"]
            .into_iter()
            .enumerate()
        {
            let i = def.param_index(name).unwrap();
            def.params[i].default = (5 + lane) as f32;
        }
        let edits = [
            ("frame", 0.37),
            ("end_a", 0.91872),
            ("start_b", 0.3819),
            ("offset", 0.23),
            ("end_c", 0.77281),
            ("start_d", 0.12573),
            ("frame", 0.91),
            ("frame", 0.),
            ("frame", 1.),
        ]
        .map(|(p, v)| (def.param_index(p).unwrap(), v));
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let input: Vec<_> = (0..256).map(|i| ((i % 31) as f32 - 15.) / 17.).collect();
        let mut output = vec![0.; edits.len() * 64 * 5];
        for ((p, v), block) in edits
            .into_iter()
            .zip(output.as_chunks_mut::<{ 64 * 5 }>().0.iter_mut())
        {
            host.set_control(node, p, v).unwrap();
            world.fill_duplex(block, 5, &input, 4);
        }
        output
    };
    let expected = render(direct);
    assert!(expected.iter().any(|v| v.abs() > 0.5));
    assert_eq!(render(def), expected);
}

#[test]
fn frames_curves_keep_the_stored_float_at_the_endpoints() {
    use super::collection::render_inputs;
    let start = 0.987_654_3;
    let end = 0.000_004_1;
    for (frame, gain) in [(0., start), (1., end)] {
        let mut controls = vec![("frame", frame), ("offset", 1.)];
        for (a, b, c, curve) in [
            ("start_a", "end_a", "curve_a", 2.),
            ("start_b", "end_b", "curve_b", 3.),
            ("start_c", "end_c", "curve_c", 4.),
            ("start_d", "end_d", "curve_d", 5.),
        ] {
            controls.extend([(a, start), (b, end), (c, curve)]);
        }
        let output = render_inputs("eurorack.frames", &controls, &[0.; 64], 1, 5);
        assert_eq!(&output.last_chunk::<5>().unwrap()[..4], &[gain; 4]);
    }
}

#[test]
fn poly_lfo_gains_match_the_original_waveforms_spreads_and_coupling() {
    let words = |s: usize| {
        let rate = [65535, 43210, 58000, 0, 59817][s % 5];
        let shape = if s == 15 {
            65535
        } else {
            (s * 4096 + s * 107) & 65535
        };
        [
            rate,
            shape,
            [32768, 0, 65535, 17777, 51000][s % 5],
            [32768, 49152, 22222, 65535, 0, 30745, 32767][s % 7],
            [32768, 0, 65535, 8192, 55323, 32767][s % 6],
        ]
    };
    for row in include_str!("../reference/frames_poly_lfo.txt").lines() {
        let mut fields = row.split_whitespace();
        let rate = fields.next().unwrap().parse().unwrap();
        let expected: [u64; 4] =
            std::array::from_fn(|_| u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
        for block in [16, 64, 128] {
            let (mut host, mut events, mut world) = plyphon::engine(Options {
                sample_rate: rate,
                block_size: block,
                input_channels: 1,
                output_channels: 5,
                ..Default::default()
            });
            register(host.registry_mut());
            let mut def = frames_definition();
            for (p, v) in [
                ("offset", 1.),
                ("input_a", 5.),
                ("input_b", 5.),
                ("input_c", 5.),
                ("input_d", 5.),
            ] {
                let i = def.param_index(p).unwrap();
                def.params[i].default = v;
            }
            let params = [
                "frame",
                "lfo_shape",
                "lfo_shape_spread",
                "lfo_spread",
                "lfo_coupling",
            ]
            .map(|p| def.param_index(p).unwrap());
            let mode = def.param_index("mode").unwrap();
            host.add_synthdef(def);
            let node = host
                .synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            let mut hashes = [14695981039346656037u64; 4];
            for s in 0..42 {
                let active = !matches!(s, 12 | 13 | 24);
                host.set_control(node, mode, f32::from(active)).unwrap();
                for (i, word) in params.into_iter().zip(words(s)) {
                    host.set_control(node, i, word as f32 / 65535.).unwrap();
                }
                let mut out = [0.; 512 * 5];
                world.fill_duplex(&mut out, 5, &[0.; 512], 1);
                for frame in out.as_chunks::<5>().0 {
                    assert!((frame[4] - frame[..4].iter().sum::<f32>()).abs() < 0.000001);
                    if active {
                        for (hash, sample) in hashes.iter_mut().zip(frame) {
                            let word = (sample * 65535.).round() as u16;
                            *hash = (*hash ^ u64::from(word)).wrapping_mul(1099511628211);
                        }
                    }
                }
            }
            assert_eq!(hashes, expected, "{rate} Hz / {block} samples");
            while let Some(event) = events.poll() {
                assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
            }
        }
    }
}

#[test]
fn poly_lfo_processes_the_four_inputs_and_offset_before_summing() {
    let render = |input: &[f32], offset| {
        super::collection::render_configured(
            "eurorack.frames",
            &[
                ("mode", 1.),
                ("frame", 0.95),
                ("lfo_shape", 0.42),
                ("lfo_shape_spread", 0.82),
                ("lfo_spread", 0.7),
                ("lfo_coupling", 0.11),
                ("offset", offset),
                ("input_a", 5.),
                ("input_b", 6.),
                ("input_c", 7.),
                ("input_d", 8.),
            ],
            input,
            4,
            5,
            48000.,
            32,
        )
    };
    let input: Vec<_> = (0..8192).map(|i| ((i % 57) as f32 - 28.) / 32.).collect();
    let cv = render(&vec![0.; input.len()], 1.);
    let processed = render(&input, 0.375);
    for ((input, gain), output) in input
        .as_chunks::<4>()
        .0
        .iter()
        .zip(cv.as_chunks::<5>().0)
        .zip(processed.as_chunks::<5>().0)
    {
        for i in 0..4 {
            assert_eq!(output[i], (input[i] + 0.375) * gain[i]);
        }
        assert!((output[4] - output[..4].iter().sum::<f32>()).abs() < 0.000001);
    }
}

#[test]
fn frame_buffer_scans_all_64_frames_and_tracks_host_edits() {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        input_channels: 0,
        output_channels: 5,
        block_size: 16,
        ..Default::default()
    });
    register(host.registry_mut());
    let mut def = frames_definition();
    let position = def.param_index("frame").unwrap();
    let curves = ["curve_a", "curve_b", "curve_c", "curve_d"].map(|s| def.param_index(s).unwrap());
    for (p, v) in [
        ("offset", 1.),
        ("frame_buffer", 3.),
        ("input_a", 5.),
        ("input_b", 5.),
        ("input_c", 5.),
        ("input_d", 5.),
    ] {
        let i = def.param_index(p).unwrap();
        def.params[i].default = v;
    }
    let norm = |n: usize| n as f32 / 65535.;
    let mut data = Vec::new();
    for i in 0..64 {
        data.push(norm(400 + i * 980));
        for lane in 0..4 {
            data.push(norm((i * 20113 + lane * 17027) & 65535));
        }
    }
    host.buffer_set(3, Box::new(plyphon::Buffer::from_interleaved(data, 5, 1.)))
        .unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut render = || {
        let mut audio = [0.; 160];
        world.fill_duplex(&mut audio, 5, &[], 0);
        *audio.last_chunk::<5>().unwrap()
    };

    for (i, row) in include_str!("../reference/frames_keyframes.txt")
        .lines()
        .enumerate()
    {
        let words = row
            .split_whitespace()
            .map(|n| n.parse::<usize>().unwrap())
            .collect::<Vec<_>>();
        host.set_control(node, position, norm(words[0])).unwrap();
        for (lane, index) in curves.into_iter().enumerate() {
            host.set_control(node, index, ((i + lane) % 6) as f32)
                .unwrap();
        }
        let out = render();
        for lane in 0..4 {
            assert!((out[lane] * 65535. - words[lane + 1] as f32).abs() < 0.02);
        }
        assert!((out[4] - out[..4].iter().sum::<f32>()).abs() < 1e-6);
    }
    // Endpoints hold. A buffered edit and an atomic sequence replacement are audible on the next block.
    host.set_control(node, position, 1.).unwrap();
    assert_eq!(render()[0], norm((63 * 20113) & 65535));
    host.buffer_set_sample(3, 63 * 5 + 1, 0.5).unwrap();
    assert_eq!(render()[0], norm(32768));
    let row = vec![0.5, 1., 0., 1., 0.];
    host.buffer_set(3, Box::new(plyphon::Buffer::from_interleaved(row, 5, 1.)))
        .unwrap();
    host.set_control(node, position, 0.).unwrap();
    assert_eq!(render(), [1., 0., 1., 0., 2.]);

    // A missing, malformed, oversized or unsorted table uses the original endpoints.
    for (channels, data) in [
        (4, vec![0.; 8]),
        (5, vec![0.; 325]),
        (5, vec![0.5; 10]),
        (5, vec![f32::NAN; 5]),
    ] {
        host.buffer_set(
            3,
            Box::new(plyphon::Buffer::from_interleaved(data, channels, 1.)),
        )
        .unwrap();
        assert_eq!(render(), [1., 0., 0., 0., 1.]);
    }
    host.buffer_free(3).unwrap();
    assert_eq!(render(), [1., 0., 0., 0., 1.]);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
}

#[test]
fn frame_response_follows_the_original_twelve_bit_command_on_each_lane() {
    for line in include_str!("../reference/frames_response.txt").lines() {
        let codes: Vec<_> = line
            .split_whitespace()
            .map(|c| c.parse::<u16>().unwrap())
            .collect();
        let level = f32::from(codes[0]) / 65535.;
        let patch = [
            ("offset", 1.),
            ("start_a", level),
            ("start_b", level),
            ("start_c", level),
            ("start_d", level),
            ("response_a", 0.),
            ("response_b", 47. / 255.),
            ("response_c", 172. / 255.),
            ("response_d", 1.),
        ];
        let samples = super::collection::render_inputs("eurorack.frames", &patch, &[0.; 128], 1, 5);
        let last = samples.last_chunk::<5>().unwrap();
        for i in 0..4 {
            let code = (-4096. / 3.75 * last[i].log10()).round() as u16;
            assert_eq!(code, codes[i + 1], "gain {} lane {i}", codes[0]);
        }
    }
}

#[test]
fn frame_clock_advances_once_wraps_and_emits_a_separate_change_pulse() {
    for (rate, block) in [(44100., 16), (48000., 64), (96000., 128)] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: rate,
            block_size: block,
            input_channels: 2,
            output_channels: 6,
            ..Default::default()
        });
        register(host.registry_mut());
        let mut def = frames_definition();
        for (p, v) in [
            ("offset", 1.),
            ("mode", 2.),
            ("frame_buffer", 5.),
            ("out_frame_change", 5.),
            ("input_advance", 6.),
            ("input_a", 7.),
            ("input_b", 7.),
            ("input_c", 7.),
            ("input_d", 7.),
        ] {
            let k = def.param_index(p).unwrap();
            def.params[k].default = v;
        }
        host.buffer_set(
            5,
            Box::new(plyphon::Buffer::from_interleaved(
                vec![
                    0., 0.1, 0., 0., 0., 0.43, 0.4, 0., 0., 0., 0.89, 0.9, 0., 0., 0.,
                ],
                5,
                1.,
            )),
        )
        .unwrap();
        host.add_synthdef(def);
        host.synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let duration = (rate * 127. * 562. / 72_000_000.).ceil() as usize;
        let input: Vec<_> = (0..2048)
            .flat_map(|i| {
                let gate = match i {
                    0..16 => 1.,
                    200..225 => 1.,
                    225..250 => 0.5,
                    250..275 => 1.,
                    489 | 776 | 1311 => 1.,
                    _ => 0.,
                };
                [gate, 0.]
            })
            .collect();
        let mut out = vec![0.; 2048 * 6];
        world.fill_duplex(&mut out, 6, &input, 2);
        let mut step = 0;
        let mut end = 0;
        for (i, frame) in out.as_chunks::<6>().0.iter().enumerate() {
            if [200, 489, 776, 1311].contains(&i) {
                step = (step + 1) % 3;
                end = i + duration;
            }
            let expected = [0.1, 0.4, 0.9][step];
            assert!(
                (frame[0] - expected).abs() < 0.00002,
                "{rate} frame {i} step {step}"
            );
            assert_eq!(frame[5], f32::from(i < end), "{rate} frame {i} trigger");
            assert_eq!(frame[4], frame[0]);
        }
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
    }
}

#[test]
fn scanning_past_a_keyframe_requires_rearming_before_another_pulse() {
    let (mut host, _, mut world) = plyphon::engine(Options {
        sample_rate: 48000.,
        block_size: 16,
        input_channels: 0,
        output_channels: 6,
        ..Default::default()
    });
    register(host.registry_mut());
    let mut def = frames_definition();
    for (p, v) in [
        ("frame", 0.549),
        ("frame_buffer", 2.),
        ("out_frame_change", 5.),
    ] {
        let i = def.param_index(p).unwrap();
        def.params[i].default = v;
    }
    let position = def.param_index("frame").unwrap();
    let data = [0.2, 0.55, 0.9]
        .into_iter()
        .flat_map(|x| [x, 1., 0., 0., 0.])
        .collect();
    host.buffer_set(2, Box::new(plyphon::Buffer::from_interleaved(data, 5, 1.)))
        .unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.frames", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    for (point, expected) in [
        (0.549, false),
        (0.551, true),
        (0.549, false),
        (0.551, false),
        (0.85, false),
        (0.549, true),
    ] {
        host.set_control(node, position, point).unwrap();
        let mut out = [0.; 128 * 6];
        world.fill_duplex(&mut out, 6, &[], 0);
        let high = out.as_chunks::<6>().0.iter().filter(|v| v[5] > 0.5).count();
        assert_eq!(high, if expected { 48 } else { 0 }, "frame {point}");
    }
}
