use super::collection::render_at;

#[test]
fn rings_reverb_tracks_the_string_and_both_modulated_delay_tails() {
    for row in include_str!("../reference/rings_reverb.txt").lines() {
        let mut fields = row.split_whitespace();
        let mode: usize = fields.next().unwrap().parse().unwrap();
        let internal = !mode.is_multiple_of(2);
        let mut input = [0.; 24576];
        input[96] = if internal { 1. } else { 0.5 };
        input[6144] = if internal { 1. } else { -0.35 };
        let params = [
            ("model", 5.),
            ("brightness", if mode < 2 { 0.41 } else { 0.75 }),
            ("damping", if mode < 2 { 0.28 } else { 0.79 }),
            ("structure", if mode < 2 { 0.25 } else { 0.93 }),
            ("position", if mode < 2 { 0.2 } else { 0.75 }),
            ("sympathetic_exciter", f32::from(internal)),
            (
                if internal {
                    "input_excitation"
                } else {
                    "input_strum"
                },
                8.,
            ),
        ];
        let output = render_at("eurorack.rings", &params, &input, 2, 48000., 16);
        for frame in [101, 233, 739, 2189, 4583, 6211, 8387, 12011, 18013, 24019] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                let actual = output[frame * 2 + lane];
                assert!(
                    (expected - actual).abs() < 0.00005,
                    "mode {mode} frame {frame} lane {lane}: {actual} vs {expected}"
                );
            }
        }
        input.swap(96, 97);
        input.swap(6144, 6145);
        for rate in [44100., 96000.] {
            let a = render_at("eurorack.rings", &params, &input, 2, rate, 16);
            assert_eq!(
                a,
                render_at("eurorack.rings", &params, &input, 2, rate, 128)
            );
            assert!(a[20000..].iter().any(|v| v.abs() > 1e-4));
        }
    }
}
