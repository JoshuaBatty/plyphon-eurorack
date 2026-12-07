use super::collection::render_at;

#[test]
fn tap_and_pll_follow_the_original_clock_through_tempo_changes() {
    let gate: Vec<_> = (0..32776)
        .map(|t| {
            let period = if t < 8192 {
                389
            } else if t < 16384 {
                71
            } else {
                179
            };
            f32::from(t % period >= period * 2 / 3)
        })
        .collect();
    for row in include_str!("../reference/stages_clock.txt").lines() {
        let f: Vec<_> = row.split_whitespace().collect();
        let patch = [
            ("function", f[0].parse().unwrap()),
            ("response", f[1].parse().unwrap()),
            ("level1", f[2].parse().unwrap()),
        ];
        let out = render_at("eurorack.stages", &patch, &gate, 2, 31250., 8);
        let mut hash = 14695981039346656037u64;
        for frame in out[16..].as_chunks::<2>().0 {
            for word in [
                (frame[0] * 32768.).round() as i32 as u16 as u64,
                frame[1] as u64,
            ] {
                hash = (hash ^ word).wrapping_mul(1099511628211);
            }
        }
        assert_eq!(hash, u64::from_str_radix(f[3], 16).unwrap(), "{row}");
    }
}
