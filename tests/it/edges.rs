use super::collection::render_at;

const EDGES_RATE: f64 = 32_000_000. / 666.;

fn render(wave: usize, hz: f32, rate: f64, block: usize, frames: usize) -> Vec<f32> {
    render_at(
        "eurorack.edges",
        &[("wave", wave as f32), ("freq_d", hz)],
        &vec![0.; frames],
        4,
        rate,
        block,
    )
}

#[test]
fn all_three_noise_sequences_match_the_original_at_four_pitches() {
    // Each hash covers 16,384 consecutive 12-bit samples from the original
    // noise renderer, as run by tests/reference/edges_noise.py.
    let references = [
        (5760, [0xaa030c56, 0x3c0caaf1, 0xf5df91bc]),
        (8839, [0x130e48d4, 0x51799739, 0xa857475c]),
        (14464, [0xed04babf, 0x0f96d4ef, 0xff65858a]),
        (15887, [0xe3a41ff0, 0x5c8007d6, 0xf0527118]),
    ];
    for (pitch, expected) in references {
        let hz = 440. * ((pitch as f32 / 128. - 69.) / 12.).exp2();
        for (index, reference) in expected.into_iter().enumerate() {
            let wave = index + 4;
            let out = render(wave, hz, EDGES_RATE, 64, 16384);
            let hash = out
                .as_chunks::<4>()
                .0
                .iter()
                .fold(2166136261u32, |hash, frame| {
                    let dac = (frame[3] * (2048. / 0.2) + 2048.).round() as u32;
                    assert!(dac < 4096);
                    (hash ^ dac).wrapping_mul(16777619)
                });
            assert_eq!(hash, reference, "pitch {pitch}, wave {wave}");
        }
    }
}

#[test]
fn chip_clock_is_independent_of_host_blocks_and_rates() {
    let frames = 8192;
    for wave in 4..=6 {
        let chip = render(wave, 330., EDGES_RATE, 16, frames * 2);
        for rate in [44100u32, 48000, 96000] {
            let out = render(wave, 330., f64::from(rate), 16, frames);
            let large = render(wave, 330., f64::from(rate), 128, frames);
            for (i, (a, b)) in out
                .as_chunks::<4>()
                .0
                .iter()
                .zip(large.as_chunks::<4>().0)
                .enumerate()
            {
                // The DAC holds its last code between timer interrupts.
                let ticks = (i as u64 + 1) * 32_000_000 / (666 * u64::from(rate));
                let expected = if ticks == 0 {
                    -0.2
                } else {
                    chip[4 * ticks as usize - 1]
                };
                assert_eq!(a[3], expected, "rate {rate}, frame {i}, wave {wave}");
                assert_eq!(a[3], b[3]);
            }
        }
    }
}

#[test]
fn exact_host_clock_boundary_reads_the_new_dac_code() {
    // Host frame 146,853 lands exactly on one of these native ticks. A
    // rounded phase step can deliver the preceding code one sample too long.
    const BOUNDARY: usize = 146_853;
    for (rate, hz, tick) in [(44_100, 11_000., 160_000), (88_200, 10_000., 80_000)] {
        let chip = render(4, hz, EDGES_RATE, 64, tick);
        let host = render(4, hz, f64::from(rate), 64, BOUNDARY.next_multiple_of(64));
        let at = |samples: &[f32], n: usize| samples[n * 4 - 1];
        assert_ne!(
            at(&chip, tick),
            at(&chip, tick - 1),
            "inaudible boundary at {rate}"
        );
        assert_eq!(at(&host, BOUNDARY), at(&chip, tick), "{rate} Hz");
    }
}

#[test]
fn selecting_a_noise_oscillator_keeps_the_three_pulse_outputs() {
    let base = render(1, 550., 48000., 64, 4096);
    for wave in 4..=6 {
        let out = render(wave, 550., 48000., 64, 4096);
        for (old, new) in base.as_chunks::<4>().0.iter().zip(out.as_chunks::<4>().0) {
            assert_eq!(old[..3], new[..3]);
        }
    }
}
