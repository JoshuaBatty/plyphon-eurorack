use super::collection::render_at;

#[test]
fn rings_fm_matches_the_reference_with_audio_strums_and_continuous_oscillation() {
    for row in include_str!("../reference/rings_fm.txt").lines() {
        let mut fields = row.split_whitespace();
        let mode: usize = fields.next().unwrap().parse().unwrap();
        let internal = mode.is_multiple_of(2);
        let input: [f32; 3072] = std::array::from_fn(|i| {
            if internal {
                f32::from(i == 96 || i == 1512)
            } else if mode != 3 && i % 521 < 91 {
                ((i % 27) as f32 - 13.) * 0.018
            } else {
                0.
            }
        });
        let params = [
            ("model", 4.),
            ("brightness", 0.64),
            ("damping", if mode == 3 { 1. } else { 0.33 }),
            ("structure", if internal { 0.81 } else { 0.37 }),
            ("position", if mode < 2 { 0.19 } else { 0.86 }),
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
        for frame in [35, 102, 137, 279, 743, 1501, 1603, 2117, 3021] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                let value = output[frame * 2 + lane];
                assert!(
                    (expected - value).abs() < 0.00001,
                    "mode {mode} frame {frame} lane {lane}: {value} vs {expected}"
                );
            }
        }
        assert!(fields.next().is_none());
        for rate in [44100., 48000., 96000.] {
            let a = render_at("eurorack.rings", &params, &input, 2, rate, 16);
            assert_eq!(
                a,
                render_at("eurorack.rings", &params, &input, 2, rate, 128)
            );
            assert!(a.iter().any(|v| v.abs() > 0.001));
        }
    }
}
