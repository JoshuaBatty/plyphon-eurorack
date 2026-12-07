use super::collection::render_configured;

fn patch(model: usize, voices: usize, internal: bool, rate: f64, block: usize) -> Vec<f32> {
    let input: Vec<_> = (0..3840)
        .flat_map(|i| {
            [
                if !internal && i % 384 == 101 { 0.5 } else { 0. },
                f32::from(i % 384 == 96),
                [0., 7., 3., 12., -5., 2., 9., 0.][(i / 384) % 8],
            ]
        })
        .collect();
    let controls = [
        ("model", model as f32),
        ("polyphony", voices as f32),
        ("input_excitation", 2.),
        ("input_strum", 3.),
        ("input_note", 4.),
        ("structure", if internal { 0.81 } else { 0.33 }),
        ("brightness", 0.58),
        ("damping", 0.53),
        ("position", 0.29),
        ("sympathetic_exciter", f32::from(internal)),
    ];
    render_configured("eurorack.rings", &controls, &input, 3, 2, rate, block)
}

#[test]
fn rings_allocates_and_excites_two_three_and_four_voices_in_every_model() {
    for row in include_str!("../reference/rings_poly.txt").lines() {
        let mut fields = row.split_whitespace();
        let model: usize = fields.next().unwrap().parse().unwrap();
        let voices = fields.next().unwrap().parse().unwrap();
        let internal = fields.next().unwrap() == "1";
        let output = patch(model, voices, internal, 48000., 16);
        for i in [112, 285, 519, 915, 1441, 1847, 2297, 2671, 3019, 3647] {
            for lane in 0..2 {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                let err = (expected - output[i * 2 + lane]).abs();
                assert!(err<0.00003, "model {model} voices {voices} internal {internal} frame {i} lane {lane}: error {err}");
            }
        }
    }
}

#[test]
fn polyphonic_gates_and_audio_do_not_depend_on_host_block_boundaries() {
    for model in 0..6 {
        for rate in [44100., 96000.] {
            let a = patch(model, 3, true, rate, 16);
            assert_eq!(a, patch(model, 3, true, rate, 128));
            assert!(a.iter().any(|v| v.abs() > 0.001));
        }
    }
}
