use super::collection::render_at;

#[test]
fn stages_lfo_matches_the_original_free_running_waveforms() {
    // From SegmentGenerator::Process with one unpatched looping ramp, primary
    // 0.875 at 31,250 Hz. At this slider position the rate is 8 * 2.0439497 Hz.
    let frames = [139, 399, 850, 1000, 1600, 1912];
    let vectors = [
        (
            0.,
            [
                0.92674494, 0.7906988, 0.5547167, 0.47622943, 0.16226786, 0.999008,
            ],
        ),
        (
            0.25,
            [
                0.25639308,
                0.7325544,
                0.77660334,
                0.66672117,
                0.227175,
                0.003472358,
            ],
        ),
        (
            0.4,
            [
                0.12470835,
                0.40820134,
                0.9090685,
                0.9621448,
                0.30459595,
                0.001528591,
            ],
        ),
        (
            0.5,
            [
                0.05203512,
                0.3735307,
                0.970741,
                0.99443156,
                0.23813003,
                0.000009865,
            ],
        ),
        (
            0.8,
            [0.34796184, 0.99418044, 1., 0.8870896, 0., 0.004712492],
        ),
        (1., [1., 1., 1., 0., 0., 1.]),
    ];
    for (shape, expected) in vectors {
        let output = render_at(
            "eurorack.stages",
            &[
                ("mode", 1.),
                ("level1", shape),
                ("time1", 1. / (8. * 2.043_949_7)),
            ],
            &[0.; 2048],
            2,
            31250.,
            8,
        );
        for (frame, target) in frames.into_iter().zip(expected) {
            let observed = output[2 * frame];
            // The original accumulates phase in f32 and interpolates its sine
            // table. The host uses f64 phase and evaluates cosine directly.
            assert!(
                (observed - target).abs() < 0.000065,
                "shape {shape}, frame {frame}: {observed} vs {target}"
            );
        }
        assert!(output
            .as_chunks::<2>()
            .0
            .iter()
            .all(|s| (0. ..=1.).contains(&s[0]) && s[1] == 1.));
    }
}

#[test]
fn stages_lfo_period_is_in_seconds_at_different_host_rates_and_block_sizes() {
    let patch = [("mode", 1.), ("level1", 0.5), ("time1", 0.125)];
    for (rate, block) in [(44100, 16), (48000, 64), (96000, 128)] {
        let n = rate / 4;
        let gates: Vec<_> = (0..n).map(|i| f32::from(i % 103 < 31)).collect();
        let output = render_at("eurorack.stages", &patch, &gates, 2, rate as f64, block);
        for i in (0..n).step_by(113) {
            let phase = (i + 1) as f64 / rate as f64 / 0.125;
            let expected = (1. - (std::f64::consts::TAU * phase).cos()) * 0.5;
            assert!(
                (output[i * 2] as f64 - expected).abs() < 0.000002,
                "rate {rate}, frame {i}"
            );
        }
    }
    // At the longest period a single-precision phase can drift over millions
    // of high-rate samples. The quarter-cycle of the sine is exactly 0.5.
    let output = render_at(
        "eurorack.stages",
        &[("mode", 1.), ("level1", 0.5), ("time1", 30.)],
        &vec![0.; 720_000],
        2,
        96000.,
        64,
    );
    assert!((output[2 * 719_999] - 0.5).abs() < 0.000002);
}

#[test]
fn stages_accepts_the_original_segment_unit_with_22_inputs() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};

    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 48000.,
        block_size: 64,
        input_channels: 1,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.stages")
        .unwrap();
    def.units
        .iter_mut()
        .find(|u| u.name == "EurorackSegments")
        .unwrap()
        .inputs
        .truncate(22);
    let gate = def.param_index("input_trigger").unwrap();
    def.params[gate].default = 2.;
    host.add_synthdef(def);
    host.synth_new("eurorack.stages", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut gates = [0.; 1024];
    gates[7] = 1.;
    let mut actual = vec![0.; 2 * gates.len()];
    world.fill_duplex(&mut actual, 2, &gates, 1);
    let expected = render_at("eurorack.stages", &[], &gates, 2, 48000., 64);
    assert!(expected[100] > 0.);
    assert_eq!(actual, expected);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
}
