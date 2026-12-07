use super::collection::render_configured;

#[test]
fn tides_original_outputs_match_the_compiled_filter_and_folders() {
    let input = [0.; 16384];
    for row in include_str!("../reference/tides_output.txt").lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        let number = |i: usize| fields[i].parse::<f32>().unwrap();
        let knob = |i| (number(i) + 32768.) / 65536.;
        let rate = number(0);
        let params = [
            ("output_stage", 1.),
            ("frequency", rate / number(1)),
            ("slope", knob(2)),
            ("shape", knob(3)),
            ("smoothness", knob(4)),
        ];
        let expected = [5, 6].map(|i: usize| u64::from_str_radix(fields[i], 16).unwrap());
        for block in [16, 64, 128] {
            let out = render_configured(
                "eurorack.tides",
                &params,
                &input,
                1,
                4,
                f64::from(rate),
                block,
            );
            let mut hash = [14695981039346656037u64; 2];
            for frame in out.as_chunks::<4>().0 {
                for (lane, scale) in [65535., 32768.].into_iter().enumerate() {
                    let word = (frame[lane] * scale).round() as i32 as u16;
                    hash[lane] = (hash[lane] ^ u64::from(word)).wrapping_mul(1099511628211);
                }
            }
            assert_eq!(hash, expected, "{row}, block {block}");
        }
    }
}

#[test]
fn tides_output_stage_keeps_triggered_and_cyclic_gate_timing() {
    let mut input = [0.; 2048];
    for frame in [49, 237, 638] {
        input[frame] = 1.;
    }
    for mode in [0., 1.] {
        let render = |stage| {
            render_configured(
                "eurorack.tides",
                &[
                    ("output_stage", stage),
                    ("frequency", 175.),
                    ("smoothness", 1.),
                    ("mode", mode),
                ],
                &input,
                1,
                4,
                48000.,
                32,
            )
        };
        let classic = render(0.);
        let original = render(1.);
        assert_ne!(classic, original);
        for (a, b) in classic
            .as_chunks::<4>()
            .0
            .iter()
            .zip(original.as_chunks::<4>().0)
        {
            assert_eq!(&a[2..], &b[2..]);
        }
    }
}
