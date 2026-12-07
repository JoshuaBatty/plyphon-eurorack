use super::collection::{render_at, render_inputs};

fn wave(frames: usize, frequency: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| 0.05 * (std::f32::consts::TAU * frequency * i as f32 / 48000.0).sin())
        .collect()
}

fn energy(samples: &[f32], width: usize, lane: usize) -> f32 {
    samples
        .chunks_exact(width)
        .map(|f| f[lane] * f[lane])
        .sum::<f32>()
        / (samples.len() / width) as f32
}

#[test]
fn links_routes_six_independent_buses() {
    let input: Vec<_> = (0..512)
        .flat_map(|i| {
            std::array::from_fn::<_, 6, _>(|lane| ((i * (lane + 1)) % 19) as f32 * 0.09 - 0.7)
        })
        .collect();
    let output = render_inputs(
        "eurorack.links",
        &[
            ("input_b", 7.),
            ("input_c", 8.),
            ("input_d", 9.),
            ("input_e", 10.),
            ("input_f", 11.),
        ],
        &input,
        6,
        6,
    );
    for (x, y) in input
        .as_chunks::<6>()
        .0
        .iter()
        .zip(output.as_chunks::<6>().0.iter())
    {
        for (actual, expected) in y.iter().zip([
            x[0],
            x[0],
            x[0],
            x[1] + x[2],
            x[1] + x[2],
            (x[3] + x[4] + x[5]) / 3.,
        ]) {
            assert!((actual - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn kinks_samples_steep_edges_and_shares_noise_with_the_jack() {
    let input: Vec<_> = (0..16384)
        .flat_map(|i| {
            let clock = if i < 4096 {
                i as f32 / 4096.
            } else {
                -1. + f32::from(i % 11 == 3) * 0.5
            };
            [i as f32 / 16384., clock]
        })
        .collect();
    let params = [("input_clock", 8.), ("noise_source", 0.)];
    let out = render_inputs("eurorack.kinks", &params, &input, 2, 7);
    let noise = render_inputs("eurorack.kinks", &[("input_clock", 8.)], &input, 2, 7);
    let mut last = 0.;
    let mut central = 0;
    for (i, (y, n)) in out
        .as_chunks::<7>()
        .0
        .iter()
        .zip(noise.as_chunks::<7>().0.iter())
        .enumerate()
    {
        if i >= 4096 && i % 11 == 3 {
            last = input[i * 2];
            assert_eq!(n[5], n[6]);
        }
        assert_eq!(last, y[6], "sample {i}");
        central += usize::from(n[5].abs() < 0.4);
    }
    assert!(central > 9000 && central < 15500, "{central}");
}

#[test]
fn ears_switches_source_and_detects_the_selected_voltage() {
    let input: Vec<_> = (0..4096)
        .flat_map(|i| [0.0, if i > 64 { 0.6 } else { 0.0 }])
        .collect();
    let settings = [
        ("gain_db", 0.),
        ("input_contact", 4.),
        ("source", 1.),
        ("attack_setting", 1.),
        ("gate_level", 1.6),
        ("threshold_setting", 2.),
    ];
    let a = render_inputs("eurorack.ears", &settings, &input, 2, 3);
    let mut higher = settings;
    higher[5].1 = 3.;
    let b = render_inputs("eurorack.ears", &higher, &input, 2, 3);
    let mut ext = settings;
    ext[2].1 = 0.;
    let c = render_inputs("eurorack.ears", &ext, &input, 2, 3);
    assert_eq!(a[a.len() - 3], 0.6);
    assert_eq!(*a.last().unwrap(), 1.6);
    assert_eq!(*b.last().unwrap(), 0.);
    assert!(c.iter().all(|x| *x == 0.));
}

#[test]
fn blades_main_and_normal_follow_the_two_routing_crossfades() {
    let input: Vec<_> = wave(4096, 230.).into_iter().flat_map(|x| [x, 0.]).collect();
    for route in [0., 0.5, 1.] {
        let params = [("routing", route), ("input_b", 4.), ("b_source", 1.)];
        let patched = render_inputs(
            "eurorack.blades",
            &[("routing", route), ("input_b", 4.), ("b_source", 2.)],
            &input,
            2,
            3,
        );
        let normal = render_inputs("eurorack.blades", &params, &input, 2, 3);
        assert!(energy(&normal[512 * 3..], 3, 1) > 1e-7);
        assert!(energy(&patched[512 * 3..], 3, 1) < 1e-12);
        for f in normal.as_chunks::<3>().0.iter() {
            assert!(
                (f[2] - (f[0] * (1. - route) + f[1] * route)).abs() < 1e-6,
                "{route} {f:?}"
            );
        }
    }
}

#[test]
fn resonance_starts_from_silence_and_pitch_tracks_an_octave() {
    let input = vec![0.; 48000];
    for (name, control, width, lane) in [
        ("eurorack.ripples", "frequency", 8, 2),
        ("eurorack.blades", "freq_a", 3, 0),
    ] {
        let mut crossings = Vec::new();
        for freq in [220., 440.] {
            let output = render_at(
                name,
                &[(control, freq), ("resonance", 1.)],
                &input,
                width,
                48000.,
                64,
            );
            let tail = &output[24000 * width..];
            assert!(tail.iter().all(|x| x.is_finite() && x.abs() < 5.));
            assert!(
                energy(tail, width, lane) > 0.001,
                "{name} failed to oscillate"
            );
            let values: Vec<_> = tail.chunks_exact(width).map(|f| f[lane]).collect();
            crossings.push(
                values
                    .windows(2)
                    .filter(|w| w[0] <= 0. && w[1] > 0.)
                    .count(),
            );
        }
        assert!(
            crossings[0].abs_diff(110) < 6 && crossings[1].abs_diff(220) < 11,
            "{name}: {crossings:?}"
        );
    }
}

#[test]
fn ripples_exposes_both_slopes_and_gain_cv_mutes_only_the_vca() {
    let input = wave(8192, 1400.);
    let base = [
        ("frequency", 400.),
        ("resonance", 0.),
        ("input_cv", -1.),
        ("slope", 0.),
        ("input_gain", -1.),
    ];
    let two = render_inputs("eurorack.ripples", &base, &input, 1, 8);
    let mut p = base;
    p[3].1 = 1.;
    p[4].1 = 12.;
    let four = render_inputs("eurorack.ripples", &p, &input, 1, 8);
    for (a, b) in two
        .as_chunks::<8>()
        .0
        .iter()
        .zip(four.as_chunks::<8>().0.iter())
    {
        assert_eq!(a[6], a[1]);
        assert_eq!(a[7], a[0]);
        assert_eq!(b[7], b[5]);
        assert_eq!(b[6], b[2]);
        assert_eq!(b[3], 0.);
        for port in [0, 1, 2, 4, 5] {
            assert_eq!(a[port], b[port]);
        }
    }
    let tail = &two[2048 * 8..];
    assert!(energy(tail, 8, 1) > energy(tail, 8, 2) * 20.);
    assert!(energy(tail, 8, 4) > energy(tail, 8, 0));
    assert!(energy(tail, 8, 3) > 1e-9);
}

#[test]
fn shelves_flat_eq_preserves_input_and_cv_moves_one_peak_an_octave() {
    let input: Vec<_> = wave(8192, 800.)
        .into_iter()
        .flat_map(|x| [x, 0.2])
        .collect();
    let base = [
        ("mid1", 400.),
        ("q1", 4.),
        ("mid2", 800.),
        ("q2", 4.),
        ("input_mid1_freq", 8.),
    ];
    let out = render_inputs("eurorack.shelves", &base, &input, 2, 7);
    for (i, f) in out.as_chunks::<7>().0.iter().enumerate() {
        assert_eq!(f[0], input[i * 2]);
        assert_eq!(&f[1..4], &f[4..7]);
    }
    let tail = &out[4096 * 7..];
    assert!(energy(tail, 7, 2) > energy(tail, 7, 1) * 0.9);
    let pad = render_inputs("eurorack.shelves", &[("pad", 1.)], &input, 2, 7);
    assert!((pad[169 * 7] - 0.5 * input[169 * 2]).abs() < 1e-7);
}

#[test]
fn shelves_gain_cv_and_two_boosted_bands_add_in_parallel() {
    let input: Vec<_> = wave(8192, 800.)
        .into_iter()
        .flat_map(|x| [x, 0.4])
        .collect();
    let render = |g1, g2, cv| {
        render_inputs(
            "eurorack.shelves",
            &[
                ("gain1", g1),
                ("gain2", g2),
                ("mid1", 800.),
                ("mid2", 800.),
                ("input_mid1_gain", cv),
            ],
            &input,
            2,
            7,
        )
    };
    let one = render(6., 0., -1.);
    let cv = render(0., 0., 8.);
    let two = render(6., 6., -1.);
    for i in 1024..8192 {
        let dry = input[i * 2];
        assert!((cv[i * 7] - one[i * 7]).abs() < 1e-6);
        assert!((two[i * 7] - (2. * one[i * 7] - dry)).abs() < 1e-6);
    }
    assert!(energy(&one[4096 * 7..], 7, 0) > 0.004);
}
#[test]
fn blades_tracks_routing_cv_inside_each_audio_block() {
    let signal: Vec<_> = wave(2048, 880.)
        .into_iter()
        .enumerate()
        .flat_map(|(i, x)| [x, -x, f32::from(i % 2 == 1)])
        .collect();
    let params = [
        ("input_b", 4.),
        ("input_routing", 5.),
        ("routing_depth", 1.),
        ("b_source", 2.),
    ];
    let out = render_inputs("eurorack.blades", &params, &signal, 3, 3);
    for (i, f) in out.as_chunks::<3>().0.iter().enumerate() {
        assert!((f[2] - f[i % 2]).abs() < 1e-7, "sample {i}: {f:?}");
    }
}

#[test]
fn blades_drive_fold_and_filter_coupling_change_the_response_independently() {
    let input: Vec<_> = wave(4096, 250.).into_iter().map(|x| x * 15.).collect();
    let mut params = [
        ("drive_a", 1.),
        ("shape_a", 0.),
        ("b_source", 2.),
        ("couple", 0.),
        ("freq_a", 3000.),
        ("freq_b", 380.),
    ];
    let clipped = render_inputs("eurorack.blades", &params, &input, 1, 3);
    params[1].1 = 1.;
    let folded = render_inputs("eurorack.blades", &params, &input, 1, 3);
    params[3].1 = 1.;
    let coupled = render_inputs("eurorack.blades", &params, &input, 1, 3);
    let mut fold_difference = 0.;
    let mut cutoff_difference = 0.;
    for ((c, f), r) in clipped
        .as_chunks::<3>()
        .0
        .iter()
        .zip(folded.as_chunks::<3>().0.iter())
        .zip(coupled.as_chunks::<3>().0.iter())
    {
        fold_difference += (c[0] - f[0]).abs();
        cutoff_difference += (f[1] - r[1]).abs();
        assert_eq!(c[1], f[1]);
        assert_eq!(f[0], r[0]);
    }
    assert!(fold_difference > 200. && cutoff_difference > 100.);
}
