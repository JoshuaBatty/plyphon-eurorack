use super::collection::render_at;

const EDGES_RATE: f64 = 32_000_000. / 666.;

fn dac_hash(mut hash: u32, frames: &[f32]) -> u32 {
    for frame in frames.as_chunks::<4>().0 {
        let code = (frame[3] * (2048. / 0.2) + 2048.).round() as u32;
        assert!(code < 4096);
        hash = (hash ^ code).wrapping_mul(16777619);
    }
    hash
}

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
            let hash = dac_hash(2166136261, &out);
            assert_eq!(hash, reference, "pitch {pitch}, wave {wave}");
        }
    }
}

#[test]
fn chip_clock_is_independent_of_host_blocks_and_rates() {
    let frames = 8192;
    for wave in 4..=9 {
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
fn selecting_a_digital_oscillator_keeps_the_three_pulse_outputs() {
    let base = render(1, 550., 48000., 64, 4096);
    for wave in 4..=9 {
        let out = render(wave, 550., 48000., 64, 4096);
        for (old, new) in base.as_chunks::<4>().0.iter().zip(out.as_chunks::<4>().0) {
            assert_eq!(old[..3], new[..3]);
        }
    }
}

#[test]
fn wavetables_match_the_original_across_pitch_zones_and_hold_rates() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};

    // Original Edges sample loops and the two AVR interpolate routines
    // executed by tests/reference/edges_noise.py.
    for (wave, reference) in [(7., 0x4c066924), (8., 0xd3281759), (9., 0xc3e8f042)] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: EDGES_RATE,
            block_size: 64,
            input_channels: 1,
            output_channels: 4,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.edges")
            .unwrap();
        let wave_index = def.param_index("wave").unwrap();
        def.params[wave_index].default = wave;
        let freq = def.param_index("freq_d").unwrap();
        let crush = def.param_index("sine_crush").unwrap();
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.edges", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut hash = 2166136261;
        let mut levels = [0., 128., 129., 175., 255.].into_iter().cycle();
        for zone in 0..8 {
            for offset in [-1, 0, 7 * 128 + 13] {
                let pitch = (12 + 16 * zone) * 128 + offset;
                if pitch > 125 * 128 {
                    continue;
                }
                let hz = 440. * ((pitch as f32 / 128. - 69.) / 12.).exp2();
                host.set_control(node, freq, hz).unwrap();
                host.set_control(node, crush, levels.next().unwrap() / 255.)
                    .unwrap();
                let mut out = [0.; 512 * 4];
                world.fill_duplex(&mut out, 4, &[0.; 512], 1);
                hash = dac_hash(hash, &out);
            }
        }
        assert_eq!(hash, reference, "wave {wave}");
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
    }
}

#[test]
fn two_input_edges_noise_unit_keeps_its_original_render() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, _, mut world) = plyphon::engine(Options {
        sample_rate: 48000.,
        block_size: 64,
        input_channels: 1,
        output_channels: 4,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.edges")
        .unwrap();
    let wave = def.param_index("wave").unwrap();
    def.params[wave].default = 6.;
    def.units
        .iter_mut()
        .find(|u| u.name == "EurorackEdgesNoise")
        .unwrap()
        .inputs
        .truncate(2);
    host.add_synthdef(def);
    host.synth_new("eurorack.edges", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut out = [0.; 4096];
    world.fill_duplex(&mut out, 4, &[0.; 1024], 1);
    assert_eq!(out.as_slice(), render(6, 330., 48000., 64, 1024));
}

#[test]
fn timer_pulses_match_counter_overflow_with_and_without_sync() {
    // The original 32 MHz clock divided by eight gives 80 ticks per 50 kHz sample.
    // The original timer table at MIDI notes 69, 76 and 81 gives these periods.
    let periods = [4545, 3033, 2272];
    let compares = [4545 * 128 / 256, 3033 * 192 / 256, 2272 * 224 / 256];
    let frames = 16384;
    let gates: Vec<_> = (0..frames)
        .flat_map(|i| {
            [
                f32::from(!(1100..2400).contains(&i)),
                f32::from(i % 2900 < 2511),
                f32::from(i < 8000),
                f32::from(i % 391 < 97),
            ]
        })
        .collect();
    for mode in [1, 2] {
        let patch = [
            ("freq_a", 440.),
            ("freq_b", 659.2551),
            ("freq_c", 880.),
            ("pulse_mode", mode as f32),
            ("input_gate_a", 4.),
            ("input_gate_b", 5.),
            ("input_gate_c", 6.),
            ("input_gate_d", 7.),
        ];
        let rendered = super::collection::render_configured(
            "eurorack.edges",
            &patch,
            &gates,
            4,
            4,
            50000.,
            32,
        );
        let mut counters = [0; 3];
        for (frame, actual) in rendered.as_chunks::<4>().0.iter().enumerate() {
            let mut high = [0; 3];
            for _ in 0..80 {
                for lane in 0..3 {
                    high[lane] += i32::from(
                        (compares[lane]..(2 * periods[lane] - compares[lane]))
                            .contains(&counters[lane]),
                    );
                    counters[lane] = (counters[lane] + 1) % (2 * periods[lane]);
                }
                if mode == 2 && counters[0] == 0 {
                    counters[1] = 0;
                }
            }
            for lane in 0..3 {
                let expected = 0.2 * (2. * high[lane] as f32 / 80. - 1.) * gates[4 * frame + lane];
                assert!(
                    (actual[lane] - expected).abs() < 0.00001,
                    "mode {mode} frame {frame} lane {lane}: {} vs {expected}",
                    actual[lane]
                );
            }
            if gates[4 * frame + 3] == 0. {
                assert_eq!(actual[3], 0.);
            }
        }
    }
}

#[test]
fn gated_digital_voice_holds_phase_and_each_timer_is_block_independent() {
    let gates: Vec<_> = (0..12288)
        .map(|i| f32::from(!(2048..4096).contains(&i)))
        .collect();
    for rate in [44100., 48000., 96000.] {
        let params = [("pulse_mode", 2.), ("wave", 8.), ("input_gate_d", 4.)];
        let a =
            super::collection::render_configured("eurorack.edges", &params, &gates, 1, 4, rate, 16);
        let b = super::collection::render_configured(
            "eurorack.edges",
            &params,
            &gates,
            1,
            4,
            rate,
            128,
        );
        assert!(a.iter().zip(b).all(|(a, b)| *a == b));
        assert!(a
            .as_chunks::<4>()
            .0
            .iter()
            .skip(2048)
            .take(2048)
            .all(|f| f[3] == 0.));
        assert!(a
            .as_chunks::<4>()
            .0
            .iter()
            .skip(4096)
            .any(|f| f[3].abs() > 0.05));
    }
}
