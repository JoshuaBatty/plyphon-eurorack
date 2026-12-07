use super::collection::render_configured;

#[test]
fn peaks_bass_drum_matches_the_reference_on_independent_channels() {
    // Each pair hashes 8,192 signed output samples from the standalone driver
    // in tests/reference/peaks_bass_drum.cc, including six distinct strikes.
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
    for (knobs, references) in cases {
        let [pitch, punch, tone, decay] = knobs.map(|v| v as f32 / 65535.);
        let parameters = [
            ("mode_a", 4.),
            ("mode_b", 4.),
            ("input_trig_a", 2.),
            ("input_trig_b", 3.),
            ("bd_pitch", pitch),
            ("bd_punch", punch),
            ("bd_tone", tone),
            ("bd_decay", decay),
        ];
        for ((rate, block), expected) in [(44100., 16), (48000., 64), (96000., 128)]
            .into_iter()
            .zip(references)
        {
            let output =
                render_configured("eurorack.peaks", &parameters, &input, 2, 2, rate, block);
            let mut hashes = [14695981039346656037u64; 2];
            for frame in output.as_chunks::<2>().0 {
                for (sample, hash) in frame.iter().zip(&mut hashes) {
                    let word = (sample * 32768.).round() as i16 as u16;
                    *hash = (*hash ^ u64::from(word)).wrapping_mul(1099511628211);
                }
            }
            assert_eq!(hashes, expected, "{knobs:?} at {rate} Hz");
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
    let lfo = render(1., 1.);
    assert_ne!(drum, lfo);
    for (modes, selected) in [((4., 1.), 0), ((1., 4.), 1)] {
        let mixed = render(modes.0, modes.1);
        for (i, sample) in mixed.into_iter().enumerate() {
            assert_eq!(sample, if i % 2 == selected { drum[i] } else { lfo[i] });
        }
    }
}
