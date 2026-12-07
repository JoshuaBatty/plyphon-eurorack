use super::collection::render_configured;

fn input() -> Vec<f32> {
    (0..128)
        .flat_map(|i| {
            let m = ((i * 13 / 5 + i / 17) % 61 - 30) as f32 / 32.;
            let c = ((i * 7 / 4 + i / 11) % 53 - 26) as f32 / 32.;
            [c, m]
        })
        .collect()
}

fn render(crossmod: f32, timbre: f32, input: &[f32], rate: f64, block: usize) -> Vec<f32> {
    render_configured(
        "eurorack.warps",
        &[
            ("input_modulator", 3.),
            ("crossmod", crossmod),
            ("timbre", timbre),
        ],
        input,
        2,
        2,
        rate,
        block,
    )
}

#[test]
fn cross_modulation_matches_the_upstream_kernels_and_sixfold_filters() {
    let input = input();
    let reference = include_str!("../reference/warps_crossmod.txt");
    for row in reference.lines() {
        let values: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let (position, timbre) = (values[0], values[1]);
        let out = render(position, timbre, &input, 96000., 32);
        let samples = [4, 7, 12, 23, 39, 59, 64, 67, 72, 83, 99, 119];
        assert_eq!(values.len(), samples.len() + 2);
        for (i, &expected) in samples.into_iter().zip(&values[2..]) {
            assert!(
                (out[2 * i] - expected).abs() < 4e-5,
                "position {position}, timbre {timbre}, sample {i}: {} vs {expected}",
                out[2 * i]
            );
        }
        for (frame, source) in out.as_chunks::<2>().0.iter().zip(input.as_chunks::<2>().0) {
            assert_eq!(frame[1], source[0], "auxiliary carrier");
        }
    }
}

#[test]
fn steady_cross_modulation_preserves_filter_history_at_host_block_boundaries() {
    let input = input();
    for mode in [0., 1., 2., 3., 4., 5.] {
        let at_96k = render(mode, 0.67, &input, 96000., 64);
        for (rate, block) in [(44100., 16), (48000., 32)] {
            assert_eq!(at_96k, render(mode, 0.67, &input, rate, block));
        }
    }
}
