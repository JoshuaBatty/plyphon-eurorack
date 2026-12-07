use super::collection::render_configured;

#[test]
fn pulse_ball_and_sequencer_outputs_match_the_original_processors() {
    let edges = [
        [0, 128, 244, 816, 852, 2200, 6204, 8252],
        [4, 72, 276, 804, 912, 2300, 4812, 8012],
    ];
    let mut gates = vec![0.; 16384 * 2];
    for (ch, positions) in edges.into_iter().enumerate() {
        for p in positions {
            for i in p..p + 3 {
                gates[2 * i + ch] = 1.;
            }
        }
    }
    for row in include_str!("../reference/peaks_functions.txt").lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        let mode = fields[0].parse::<f32>().unwrap();
        let ch = fields[1].parse::<usize>().unwrap();
        let mut params = vec![
            ("mode_a", mode),
            ("mode_b", mode),
            ("input_trig_a", 2.),
            ("input_trig_b", 3.),
        ];
        for (i, names) in [["a1", "b1"], ["a2", "b2"], ["a3", "b3"], ["a4", "b4"]]
            .iter()
            .enumerate()
        {
            params.push((names[ch], fields[2 + i].parse::<f32>().unwrap() / 65535.));
        }
        let expected = u64::from_str_radix(fields[6], 16).unwrap();
        for block in [16, 128] {
            let out = render_configured("eurorack.peaks", &params, &gates, 2, 2, 48000., block);
            let hash = out
                .iter()
                .skip(ch)
                .step_by(2)
                .fold(14695981039346656037u64, |hash, s| {
                    (hash ^ u64::from((s * 32768.).round() as i16 as u16))
                        .wrapping_mul(1099511628211)
                });
            assert_eq!(
                hash, expected,
                "mode {mode}, channel {ch}, settings {row}, block {block}"
            );
        }
    }
}

#[test]
fn a_short_clock_between_control_ticks_reaches_the_pulse_processors() {
    let mut gates = [0.; 2048];
    gates[13] = 1.;
    gates[37] = 1.;
    for mode in [8., 9.] {
        let params = [
            ("mode_a", mode),
            ("a1", if mode == 9. { 1. } else { 0. }),
            ("a2", 0.3),
            ("a3", 0.1),
            ("a4", 0.8),
            ("input_trig_a", 2.),
        ];
        for rate in [44100., 96000.] {
            let patch =
                |block| render_configured("eurorack.peaks", &params, &gates, 1, 2, rate, block);
            let output = patch(16);
            assert_eq!(output, patch(128));
            assert!(output.iter().step_by(2).any(|x| *x > 0.));
        }
    }
}
