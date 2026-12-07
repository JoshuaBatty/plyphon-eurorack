use super::collection::render_configured;

#[test]
fn original_four_output_generator_matches_all_modes_and_clock_sources() {
    let input: Vec<_> = (0..8200)
        .flat_map(|t| {
            let period = if t < 4096 { 311 } else { 137 };
            [
                f32::from(t % 1729 > 225 && t % 1729 < 1241),
                f32::from(t % period > period / 3),
            ]
        })
        .collect();
    for row in include_str!("../reference/tides2_generator.txt").lines() {
        let f: Vec<_> = row.split_whitespace().collect();
        let clock: i32 = f[3].parse().unwrap();
        let patch = [
            ("function", f[0].parse::<f32>().unwrap() + 1.),
            ("output_mode", f[1].parse().unwrap()),
            ("range", f[2].parse().unwrap()),
            ("input_clock", if clock == 0 { -1. } else { 5. }),
            ("clock_gate", f32::from(clock == 2)),
            ("clock_ratio", 7.),
            ("frequency", 317.25),
            ("slope", 0.3125),
            ("shape", 0.6875),
            ("shift", 0.8125),
            (
                "smoothness",
                match clock {
                    0 => 0.9375,
                    1 => 0.3125,
                    _ => 0.5,
                },
            ),
        ];
        let out = render_configured("eurorack.tides2", &patch, &input, 2, 4, 48000., 8);
        let mut hash = 14695981039346656037u64;
        for x in &out[32..] {
            hash =
                (hash ^ u64::from((x * 32768.).round() as i32 as u32)).wrapping_mul(1099511628211);
        }
        assert_eq!(hash, u64::from_str_radix(f[4], 16).unwrap(), "{row}");
    }
}
