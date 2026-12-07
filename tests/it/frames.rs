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
