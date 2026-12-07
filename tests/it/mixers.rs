use super::collection::render_inputs;

fn assert_frame(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (&got, &want)) in actual.iter().zip(expected).enumerate() {
        assert!((got - want).abs() < 2e-5, "channel {i}: {got} vs {want}");
    }
}

#[test]
fn shades_switches_reference_voltage_and_knob_range() {
    let input: Vec<_> = [-0.25, 0., 0.75].into_iter().cycle().take(192).collect();
    let params = [
        ("source_a", 1.),
        ("gain_a", -1.),
        ("source_b", 2.),
        ("gain_b", 0.),
        ("mode_b", 1.),
        ("gain_c", 0.5),
        ("offset_c", 0.25),
        ("break_a", 1.),
        ("break_b", 1.),
    ];
    let out = render_inputs("eurorack.shades", &params, &input, 1, 3);
    for (&sample, frame) in input.iter().zip(out.as_chunks::<3>().0) {
        assert_frame(frame, &[-1., 1., (sample + 0.25) * 0.5]);
    }

    let params = [
        ("source_a", 1.),
        ("mode_a", 1.),
        ("gain_a", -1.),
        ("source_b", 2.),
        ("mode_b", 1.),
        ("gain_b", 1.),
        ("source_c", 3.),
        ("gain_c", 1.),
        ("break_b", 1.),
    ];
    let out = render_inputs("eurorack.shades", &params, &input, 1, 3);
    for frame in out.as_chunks::<3>().0 {
        assert_frame(frame, &[0., 2., 0.]);
    }
}

#[test]
fn shades_limits_each_mix_before_passing_it_downstream() {
    let params = [
        ("source_a", 2.),
        ("source_b", 2.),
        ("source_c", 2.),
        ("gain_a", 1.),
        ("gain_b", 1.),
        ("gain_c", -1.),
    ];
    let out = render_inputs("eurorack.shades", &params, &[0.; 128], 1, 3);
    for frame in out.as_chunks::<3>().0 {
        assert_frame(frame, &[2., 2.4, 0.4]);
    }
}

#[test]
fn blinds_multiplies_signed_audio_and_limits_bipolar_gain() {
    let samples = [
        [0.5, 1.5],
        [0.5, -1.5],
        [-0.5, -1.5],
        [-0.5, 1.5],
        [0., 0.5],
    ];
    let input: Vec<f32> = samples.into_iter().cycle().take(320).flatten().collect();
    let params = [
        ("input_cv_a", 5.),
        ("input_cv_b", 5.),
        ("input_cv_c", 5.),
        ("input_cv_d", 5.),
        ("source_b", 1.),
        ("gain_b", -0.5),
        ("depth_b", -0.5),
        ("gain_c", 1.),
        ("gain_d", -1.),
    ];
    let out = render_inputs("eurorack.blinds", &params, &input, 2, 4);
    for (pair, frame) in input.as_chunks::<2>().0.iter().zip(out.as_chunks::<4>().0) {
        let (signal, cv) = (pair[0], pair[1]);
        assert_frame(
            frame,
            &[
                signal * cv,
                -0.5 - 0.5 * cv,
                signal * (1. + cv).clamp(-2., 2.),
                signal * (-1. + cv).clamp(-2., 2.),
            ],
        );
    }
}

#[test]
fn blinds_clips_a_running_mix_on_both_polarities() {
    let input: Vec<_> = [0.9, -0.9].into_iter().cycle().take(128).collect();
    let params = [
        ("source_a", 1.),
        ("source_b", 1.),
        ("source_c", 1.),
        ("source_d", 1.),
        ("depth_d", -1.),
        ("cascade", 1.),
    ];
    let out = render_inputs("eurorack.blinds", &params, &input, 1, 4);
    for (&cv, frame) in input.iter().zip(out.as_chunks::<4>().0) {
        let limited = (3. * cv).clamp(-2.4, 2.4);
        assert_frame(frame, &[cv, 2. * cv, limited, limited - cv]);
    }
}

#[test]
fn veils_response_tracks_the_manuals_patch_graph() {
    // The manual's plot uses 0..1 from exponential to linear.
    // The bank's curve control turns in the opposite direction.
    let samples = [-1., 0., 0.5, 1., 1.6, 2.4];
    let input: Vec<f32> = samples
        .into_iter()
        .cycle()
        .zip([0.01, -0.01].into_iter().cycle())
        .take(192)
        .flat_map(|(cv, signal)| [signal, cv])
        .collect();
    let params = [
        ("input_cv_a", 5.),
        ("input_cv_b", 5.),
        ("input_cv_c", 5.),
        ("input_cv_d", 5.),
        ("curve_b", 1.),
        ("curve_c", 0.5),
        ("cv_source_d", 1.),
        ("cv_amount_d", 0.5),
        ("level_d", 0.2),
    ];
    let out = render_inputs("eurorack.veils", &params, &input, 2, 4);
    for (pair, frame) in input.as_chunks::<2>().0.iter().zip(out.as_chunks::<4>().0) {
        let (signal, cv) = (pair[0], pair[1].max(0.));
        assert_frame(
            frame,
            &[
                signal * cv,
                (signal * cv.powi(10)).clamp(-2.28, 2.28),
                signal * cv.powf(20. / 11.),
                signal,
            ],
        );
    }
}

#[test]
fn veils_adds_offset_after_the_cv_slider_and_limits_each_amplifier() {
    let input: Vec<f32> = (0..128).flat_map(|_| [1., -1., 0.5]).collect();
    let params = [
        ("input_b", 5.),
        ("input_c", 6.),
        ("input_d", 6.),
        ("input_cv_c", 5.),
        ("cv_amount_c", 0.5),
        ("level_c", 1.6),
        ("cv_source_a", 1.),
        ("curve_a", 1.),
        ("cv_source_b", 1.),
        ("curve_b", 1.),
        ("cascade", 1.),
    ];
    let out = render_inputs("eurorack.veils", &params, &input, 3, 4);
    for frame in out.as_chunks::<4>().0 {
        // Both saturated VCA outputs cancel at B. C receives a -5 V CV.
        assert_frame(frame, &[2.28, 0., 0.55, 1.05]);
    }

    let params = [
        ("cv_source_a", 1.),
        ("cv_source_b", 1.),
        ("input_c", 5.),
        ("cv_source_c", 1.),
        ("cascade", 1.),
    ];
    let out = render_inputs("eurorack.veils", &params, &input, 3, 4);
    for frame in out.as_chunks::<4>().0 {
        assert_frame(frame, &[1.6, 2.28, 0.68, 1.68]);
    }
}

#[test]
fn every_intermediate_output_can_break_the_mix_independently() {
    for (name, channels, lane) in [
        ("eurorack.shades", 3, 0.25),
        ("eurorack.blinds", 4, 0.0625),
        ("eurorack.veils", 4, 0.0625),
    ] {
        for mask in 0..(1 << (channels - 1)) {
            let mut params = if channels == 3 {
                vec![("gain_b", 1.), ("gain_c", 1.)]
            } else {
                vec![("cascade", 1.)]
            };
            let mut expected = vec![lane; channels];
            for (i, &jack) in ["break_a", "break_b", "break_c"]
                .iter()
                .take(channels - 1)
                .enumerate()
            {
                if mask & (1 << i) == 0 {
                    expected[i + 1] += expected[i];
                } else {
                    params.push((jack, 1.));
                }
            }
            let out = render_inputs(name, &params, &[0.25; 128], 1, channels);
            for frame in out.chunks_exact(channels) {
                assert_frame(frame, &expected);
            }
        }
    }
}
