use super::collection::render_configured;

const RATE: usize = 31089;
const PROBES: [usize; 24] = [
    0, 63, 64, 68, 98, 205, 255, 310, 383, 520, 650, 690, 800, 1279, 1400, 1500, 1530, 1800, 2200,
    2870, 4096, 4352, 7200, 8191,
];

fn source(i: usize) -> [f32; 4] {
    let a = match i {
        0..64 => 2048,
        64..1280 => 24576,
        _ => 8192,
    };
    let b = if i < 1024 { -16384 } else { -6144 };
    let excite_a = match i {
        256..384 => 1025,
        1500..2200 => -30720,
        _ => 0,
    };
    let excite_b = match i {
        512..1024 => -16000,
        4096..7168 => 24576,
        _ => 0,
    };
    [a, b, excite_a, excite_b].map(|v| v as f32 / 32768.)
}

fn render_codes(rate: usize, block: usize, patch: &[i32]) -> Vec<[i32; 2]> {
    let input: Vec<_> = (0..(8192 * rate).div_ceil(RATE))
        .flat_map(|i| source(i * RATE / rate))
        .collect();
    let patch = [
        ("input_a", 2.),
        ("input_b", 3.),
        ("input_excite_a", 4.),
        ("input_excite_b", 5.),
        ("mode", patch[0] as f32),
        ("threshold", patch[1] as f32 / 65535.),
        ("amount", patch[2] as f32 / 65535.),
    ];
    let out = render_configured("eurorack.streams", &patch, &input, 4, 2, rate as f64, block);
    out.as_chunks::<2>()
        .0
        .iter()
        .zip(input.as_chunks::<4>().0)
        .map(|(out, input)| {
            std::array::from_fn(|ch| {
                let db = 20. * (out[ch] / input[ch]).log10();
                (32767. + db * (256. / 1.55)).round() as i32
            })
        })
        .collect()
}

#[test]
fn both_compressor_knees_and_sidechains_match_the_streams_gain_codes() {
    for row in include_str!("../reference/streams_compressor.txt").lines() {
        let values: Vec<i32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let out = render_codes(RATE, 32, &values[..3]);
        let reference = values[3..].as_chunks::<2>().0;
        assert_eq!(reference.len(), PROBES.len());
        for (i, sample) in PROBES.into_iter().zip(reference) {
            assert_eq!(out[i], *sample, "patch {:?}, frame {i}", &values[..3]);
        }
    }
}

#[test]
fn attack_and_release_follow_time_across_host_rates_and_blocks() {
    let patch = [4, 16384, 16384];
    let reference = render_codes(RATE, 16, &patch);
    assert_eq!(reference, render_codes(RATE, 128, &patch));
    // Below the detector rate, several ticks can read the same host sample.
    let slow = render_codes(16000, 16, &patch);
    for (i, codes) in slow[..32].iter().enumerate() {
        assert_eq!(*codes, reference[i * RATE / 16000]);
    }
    for (rate, block) in [(44100, 16), (48000, 64), (96000, 128)] {
        let out = render_codes(rate, block, &patch);
        for (i, codes) in reference.iter().enumerate() {
            assert_eq!(
                out[(i * rate).div_ceil(RATE)],
                *codes,
                "rate {rate}, sample {i}"
            );
        }
    }
}
