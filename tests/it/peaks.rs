use super::collection::render_configured;

#[test]
fn peaks_bass_drum_matches_the_reference_on_independent_channels() {
    // Each pair hashes 8,192 signed output samples from the standalone driver
    // in tests/reference/peaks_drums.cc, including six distinct strikes.
    let cases = [
        (
            [32768, 65535, 32768, 32768],
            [
                [0x4e7223c2cbf385d9, 0xb874b81de9ad33c2],
                [0xb9ec69d1e97140dc, 0x41f2aceb2f2bed8c],
                [0x107c49fb8cf0884f, 0x95e17ecc3d7028c9],
            ],
        ),
        (
            [0, 0, 0, 0],
            [
                [0xe9261c4c6f058023, 0xabf7f08fbdd4231e],
                [0xc7a05db00a8c0633, 0x5ae1978d0c8fb7f4],
                [0xb3a61ec9e981e51d, 0x0a43affb3dcb2e9b],
            ],
        ),
        (
            [65535, 54321, 65535, 65535],
            [
                [0x9d238c97a5a4ee87, 0x3eec86731a1bcb3e],
                [0x2b0e3dd1e7beb245, 0x4b58ea05d665ba8d],
                [0x2c7ff00c51fe09a3, 0x9c28d395f9a5cb41],
            ],
        ),
    ];
    check_drums(4., ["bd_pitch", "bd_punch", "bd_tone", "bd_decay"], cases);
}

#[test]
fn peaks_snare_matches_the_original_during_isolated_hits_and_rolls() {
    check_reference_drums(
        5.,
        ["sd_frequency", "sd_tone", "sd_snappy", "sd_decay"],
        include_str!("../reference/peaks_snare.txt"),
    );
}

#[test]
fn original_hi_hat_and_fm_drum_follow_their_native_clocks() {
    let knobs = ["fm_frequency", "fm_amount", "fm_decay", "fm_color"];
    check_reference_drums(6., knobs, include_str!("../reference/peaks_hat.txt"));
    check_reference_drums(7., knobs, include_str!("../reference/peaks_fm.txt"));
}

fn check_reference_drums(mode: f32, names: [&str; 4], reference: &str) {
    let cases = reference.lines().map(|row| {
        let mut fields = row.split_whitespace();
        let knobs = std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        let hashes = std::array::from_fn(|_| {
            std::array::from_fn(|_| u64::from_str_radix(fields.next().unwrap(), 16).unwrap())
        });
        (knobs, hashes)
    });
    check_drums(mode, names, cases);
}

fn check_drums(
    mode: f32,
    names: [&str; 4],
    cases: impl IntoIterator<Item = ([u16; 4], [[u64; 2]; 3])>,
) {
    let triggers = [
        [7, 121, 197, 2999, 3004, 6741],
        [19, 65, 517, 2505, 5821, 6179],
    ];
    let mut input = vec![0.; 8192 * 2];
    for (channel, edges) in triggers.into_iter().enumerate() {
        for (i, start) in edges.into_iter().enumerate() {
            // Mix single-sample impulses with held gates.
            for frame in start..start + if i % 2 == 0 { 1 } else { 3 } {
                input[2 * frame + channel] = 1.;
            }
        }
    }
    if mode == 5. {
        for hit in 0..32 {
            for lane in 0..2 {
                input[2 * (3300 + hit * 3 + lane) + lane] = 1.;
            }
        }
    }
    for (knobs, references) in cases {
        let mut parameters = vec![
            ("mode_a", mode),
            ("mode_b", mode),
            ("input_trig_a", 2.),
            ("input_trig_b", 3.),
        ];
        parameters.extend(names.into_iter().zip(knobs.map(|v| f32::from(v) / 65535.)));
        for (rate, expected) in [44100., 48000., 96000.].into_iter().zip(references) {
            for block in [16, 64, 128] {
                let output =
                    render_configured("eurorack.peaks", &parameters, &input, 2, 2, rate, block);
                let mut hashes = [14695981039346656037u64; 2];
                for frame in output.as_chunks::<2>().0 {
                    for (sample, hash) in frame.iter().zip(&mut hashes) {
                        let word = (sample * 32768.).round() as i16 as u16;
                        *hash = (*hash ^ u64::from(word)).wrapping_mul(1099511628211);
                    }
                }
                assert_eq!(hashes, expected, "{knobs:?} at {rate} Hz / {block} samples");
            }
        }
    }
}

#[test]
fn peaks_selects_the_resonant_drum_separately_on_each_channel() {
    let mut input = [0.; 1024];
    input[17] = 1.;
    input[61] = 1.;
    let render = |a, b| {
        render_configured(
            "eurorack.peaks",
            &[("mode_a", a), ("mode_b", b)],
            &input,
            1,
            2,
            48000.,
            32,
        )
    };
    let drum = render(4., 4.);
    for other in [1., 5.] {
        let both = render(other, other);
        assert_ne!(drum, both);
        for (modes, selected) in [((4., other), 0), ((other, 4.), 1)] {
            let mixed = render(modes.0, modes.1);
            for (i, sample) in mixed.into_iter().enumerate() {
                assert_eq!(sample, if i % 2 == selected { drum[i] } else { both[i] });
            }
        }
    }
}
