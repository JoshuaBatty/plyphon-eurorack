use super::collection::render_configured;

#[test]
fn single_segment_cv_matches_the_original_processors() {
    let input: Vec<_> = (0..65536)
        .flat_map(|n| {
            [
                f32::from(n % 991 >= 733),
                (((n / 8 * 37) % 127) as f32 - 64.) / 64.,
            ]
        })
        .collect();
    for row in include_str!("../reference/stages_cv.txt").lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        let patch = [
            ("function", fields[0].parse().unwrap()),
            ("response", fields[1].parse().unwrap()),
            ("input_cv", 3.),
        ];
        let expected = u64::from_str_radix(fields[2], 16).unwrap();
        for block in [8, 64] {
            let audio = render_configured("eurorack.stages", &patch, &input, 2, 2, 31250., block);
            let mut hash = 14695981039346656037u64;
            for s in audio.as_chunks::<2>().0 {
                for word in [(s[0] * 32768.).round() as i32 as u16 as u64, s[1] as u64] {
                    hash = (hash ^ word).wrapping_mul(1099511628211);
                }
            }
            assert_eq!(hash, expected, "{row}, block {block}");
        }
    }
}
