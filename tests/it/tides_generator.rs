use super::collection::render_configured;

#[test]
fn native_envelopes_shapes_and_external_clock_match_the_original_generator() {
    let inputs: Vec<_> = (0..32768)
        .flat_map(|t| {
            let period = if t < 8192 {
                293
            } else if t < 16384 {
                731
            } else {
                463
            };
            [
                f32::from(t % 4801 > 475 && t % 4801 < 4011),
                f32::from(t % period > period / 2),
            ]
        })
        .collect();
    for row in include_str!("../reference/tides_generator.txt").lines() {
        let f: Vec<_> = row.split_whitespace().collect();
        let ratio: f32 = f[2].parse().unwrap();
        let k = f[3] == "1";
        let patch = [
            ("range", f[0].parse().unwrap()),
            ("function", f[1].parse().unwrap()),
            ("input_clock", if ratio == 0. { -1. } else { 5. }),
            ("clock_ratio", ratio),
            ("frequency", 130.81278),
            ("slope", if k { 0.1875 } else { 0.6875 }),
            ("shape", if k { 0.75 } else { 0.25 }),
            ("smoothness", if k { 0.875 } else { 0.1875 }),
        ];
        let out = render_configured("eurorack.tides", &patch, &inputs, 2, 4, 48000., 64);
        let mut hash = 14695981039346656037u64;
        for s in out.as_chunks::<4>().0 {
            for w in [
                (s[0] * 65535.).round() as u16,
                (s[1] * 32768.).round() as i32 as u16,
                s[2] as u16,
                s[3] as u16,
            ] {
                hash = (hash ^ u64::from(w)).wrapping_mul(1099511628211);
            }
        }
        assert_eq!(hash, u64::from_str_radix(f[4], 16).unwrap(), "{row}");
    }
}
