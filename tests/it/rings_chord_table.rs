use super::{select_chord, CHORDS};

#[test]
fn all_eight_intervals_match_each_upstream_voicing() {
    let expected = include_str!("../reference/rings_chords.txt")
        .lines()
        .next()
        .unwrap();
    let hash = CHORDS
        .iter()
        .flatten()
        .fold(0xcbf29ce484222325_u64, |hash, value| {
            (hash ^ u64::from(value.to_bits())).wrapping_mul(0x100000001b3)
        });
    assert_eq!(hash, u64::from_str_radix(expected, 16).unwrap());
}

#[test]
fn each_boundary_holds_the_previous_chord_until_structure_crosses_the_deadband() {
    for lower in 0..10 {
        let upper = lower + 1;
        let at = |fraction: f32| (lower as f32 + fraction) / 10.;
        assert_eq!(select_chord(at(0.599), lower), lower);
        assert_eq!(select_chord(at(0.601), lower), upper);
        assert_eq!(select_chord(at(0.401), upper), upper);
        assert_eq!(select_chord(at(0.399), upper), lower);
    }
    assert_eq!(select_chord(-1., 10), 0);
    assert_eq!(select_chord(2., 0), 10);
    assert_eq!(select_chord(f32::NAN, 5), 5);
}
