use super::collection::render_at;

#[test]
fn elements_modal_body_and_space_match_the_original_external_input() {
    for row in include_str!("../reference/elements_body.txt").lines() {
        let mut fields = row.split_whitespace();
        let n: usize = fields.next().unwrap().parse().unwrap();
        let mut input = [0.; 24576];
        input[99] = 0.5;
        input[4097] = -0.35;
        let knobs = [
            ("voice", 1.),
            ("frequency", 220.),
            ("input_gate", 8.),
            ("bow", 0.),
            ("blow", 0.),
            ("strike", 0.),
            ("geometry", if n > 1 { 0.73 } else { 0.28 }),
            ("damping", 0.54),
            ("position", 0.32),
            ("brightness", 0.62),
            ("space", [0.03, 0.48, 0.99, 1.8][n]),
        ];
        let out = render_at("eurorack.elements", &knobs, &input, 2, 32000., 16);
        for i in [99, 112, 205, 317, 1541, 4191, 7209, 10523, 17231, 23909] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                assert!(
                    (out[i * 2 + lane] - expected).abs() < 0.0001,
                    "space {n} frame {i} lane {lane}: {} vs {expected}",
                    out[i * 2 + lane]
                );
            }
        }
        for rate in [44100., 96000.] {
            let a = render_at("eurorack.elements", &knobs, &input, 2, rate, 16);
            assert_eq!(
                a,
                render_at("eurorack.elements", &knobs, &input, 2, rate, 128)
            );
            assert!(a.iter().any(|v| v.abs() > 0.001));
        }
    }
}
