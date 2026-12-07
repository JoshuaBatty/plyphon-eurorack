use super::collection::render_configured;

#[test]
fn xy_outputs_follow_upstream_phases_distributions_registers_and_scales() {
    let fixture = include_str!("../reference/marbles_xy.txt");
    let mut input = Vec::new();
    for i in 0..32768 {
        input.extend([
            f32::from(i % 777 < 90),
            f32::from(i == 16000),
            ((i / 4000) % 5) as f32 * 5.0 - 11.0,
        ]);
    }
    for scenario in 0..8 {
        let (memory, deja_vu) = match scenario {
            3 => (0.17, 2.0),
            4 => (0.88, 1.0),
            _ => (0.17, 0.0),
        };
        let params = [
            ("model", 2.0),
            ("rate", 32.0),
            ("seed", 42.0),
            ("jitter", 0.25),
            ("bias", 0.47),
            ("length", 7.0),
            ("memory", memory),
            ("input_reset", 9.0),
            ("input_register", 10.0),
            ("xy_mode", (scenario % 3 + 1) as f32),
            ("range_x", (scenario % 3) as f32),
            ("clock_x", [0., 1., 2., 3., 4., 2., 2., 2.][scenario]),
            ("register_x", f32::from(scenario >= 5)),
            ("spread", 0.71),
            ("bias_x", 0.32),
            (
                "steps_x",
                match scenario {
                    0 => 0.11,
                    4 => 0.5,
                    _ => 0.83,
                },
            ),
            ("deja_vu_x", deja_vu),
            ("scale", (scenario % 6) as f32),
            ("bias_y", 0.65),
            ("spread_y", 0.59),
            ("steps_y", if scenario % 2 == 1 { 0.15 } else { 0.89 }),
            ("ratio_y", if scenario % 2 == 1 { 10.0 } else { 7.0 }),
            ("xy_units", 1.0),
            ("out_y", 7.0),
        ];
        let out = render_configured("eurorack.marbles", &params, &input, 3, 8, 32000.0, 64);
        let mut count = 0;
        for line in fixture.lines() {
            let mut cols = line.split_whitespace();
            if cols.next().unwrap().parse::<usize>().unwrap() != scenario {
                continue;
            }
            let i: usize = cols.next().unwrap().parse().unwrap();
            for lane in [3, 4, 5, 7] {
                let expected: f32 = cols.next().unwrap().parse().unwrap();
                let actual = out[8 * i + lane];
                assert!(
                    (actual - expected).abs() < 0.00012,
                    "scenario {scenario} frame {i} lane {lane}: {actual} vs {expected}"
                );
            }
            count += 1;
        }
        assert_eq!(count, 26);
        assert!(out.as_chunks::<8>().0.iter().all(|frame| frame[6] == 0.0));
    }
}
