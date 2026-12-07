use super::collection::render_configured;

#[test]
fn twenty_band_vocoder_tracks_the_original_formant_release_and_freeze() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let probes = [
        61, 127, 347, 559, 811, 1207, 2197, 3187, 4201, 5103, 6721, 8103, 9781, 12007, 14393,
    ];
    for (patch, row) in include_str!("../reference/warps_vocoder.txt")
        .lines()
        .enumerate()
    {
        let v: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        for (hold, block) in [(1, 16), (1, 64), (2, 64)] {
            let (mut host, mut events, mut world) = plyphon::engine(Options {
                sample_rate: 96000. * hold as f64,
                block_size: block,
                input_channels: 2,
                output_channels: 2,
                ..Default::default()
            });
            register(host.registry_mut());
            let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
                .unwrap()
                .into_iter()
                .find(|(d, _, _)| d.name == "eurorack.warps")
                .unwrap();
            let release = def.param_index("vocoder_release").unwrap();
            for (control, value) in [
                ("input_carrier", 2.),
                ("input_modulator", 3.),
                ("vocoder_release", v[1]),
                ("timbre", v[0]),
            ] {
                let idx = def.param_index(control).unwrap();
                def.params[idx].default = value;
            }
            host.add_synthdef(def);
            let node = host
                .synth_new("eurorack.warps", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            let input: Vec<f32> = (0..14528 * hold)
                .flat_map(|j| {
                    let i = (j / hold) as i32;
                    let c = ((i * 43) % 257 - 128) as f32 / 128.;
                    let m = if i < 4800 {
                        if i % 97 < 43 {
                            0.75
                        } else {
                            -0.375
                        }
                    } else if i < 9600 {
                        if i % 11 < 3 {
                            0.5
                        } else {
                            -0.625
                        }
                    } else {
                        0.
                    };
                    [c, m]
                })
                .collect();
            let split = 4800 * hold * 2;
            let mut out = vec![0.; input.len()];
            world.fill_duplex(&mut out[..split], 2, &input[..split], 2);
            if patch == 3 {
                host.set_control(node, release, 1.).unwrap();
            }
            world.fill_duplex(&mut out[split..], 2, &input[split..], 2);
            while let Some(e) = events.poll() {
                assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
            }
            for (&i, &target) in probes.iter().zip(&v[2..]) {
                let j = (i + 60) * hold * 2;
                assert!(
                    (out[j] - target).abs() < 2e-5,
                    "patch {patch}, sample {i}: {} vs {target}",
                    out[j]
                );
                assert_eq!(out[j + 1], input[j]);
            }
        }
    }
}

fn input() -> Vec<f32> {
    (0..128)
        .flat_map(|i| {
            let m = ((i * 13 / 5 + i / 17) % 61 - 30) as f32 / 32.;
            let c = ((i * 7 / 4 + i / 11) % 53 - 26) as f32 / 32.;
            [c, m]
        })
        .collect()
}

fn render(crossmod: f32, timbre: f32, input: &[f32], rate: f64, block: usize) -> Vec<f32> {
    render_configured(
        "eurorack.warps",
        &[
            ("input_modulator", 3.),
            ("crossmod", crossmod),
            ("timbre", timbre),
        ],
        input,
        2,
        2,
        rate,
        block,
    )
}

#[test]
fn cross_modulation_matches_the_upstream_kernels_and_sixfold_filters() {
    let input = input();
    let reference = include_str!("../reference/warps_crossmod.txt");
    for row in reference.lines() {
        let values: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let (position, timbre) = (values[0], values[1]);
        let out = render(position, timbre, &input, 96000., 32);
        let samples = [4, 7, 12, 23, 39, 59, 64, 67, 72, 83, 99, 119];
        assert_eq!(values.len(), samples.len() + 2);
        for (i, &expected) in samples.into_iter().zip(&values[2..]) {
            assert!(
                (out[2 * i] - expected).abs() < 4e-5,
                "position {position}, timbre {timbre}, sample {i}: {} vs {expected}",
                out[2 * i]
            );
        }
        for (frame, source) in out.as_chunks::<2>().0.iter().zip(input.as_chunks::<2>().0) {
            assert_eq!(frame[1], source[0], "auxiliary carrier");
        }
    }
}

#[test]
fn steady_cross_modulation_preserves_filter_history_at_host_block_boundaries() {
    let input = input();
    for mode in [0., 1., 2., 3., 4., 5.] {
        let at_96k = render(mode, 0.67, &input, 96000., 64);
        for (rate, block) in [(44100., 16), (48000., 32)] {
            assert_eq!(at_96k, render(mode, 0.67, &input, rate, block));
        }
    }
}

fn shift(patch: &[f32], input: &[f32], rate: usize, block: usize) -> Vec<f32> {
    render_configured(
        "eurorack.warps",
        &[
            ("input_modulator", 3.),
            ("shift_mode", patch[0]),
            ("shift", patch[1]),
            ("shift_cv", patch[2]),
            ("timbre", patch[3]),
            ("shift_feedback", patch[4]),
            ("shift_mix", patch[5]),
        ],
        input,
        2,
        2,
        rate as f64,
        block,
    )
}

#[test]
fn frequency_shifter_matches_both_upstream_outputs_for_all_carriers() {
    let input: Vec<_> = (0..768)
        .flat_map(|i| {
            [
                ((i * 1237 + i / 7) % 32749 - 16374) as f32 / 32768.,
                ((i * 877 + i / 19) % 28672 - 14336) as f32 / 32768.,
            ]
        })
        .collect();
    let probes = [
        0, 1, 7, 19, 37, 58, 59, 60, 64, 87, 119, 120, 191, 239, 320, 411, 511, 639, 661, 719,
    ];
    for row in include_str!("../reference/warps_shifter.txt").lines() {
        let v: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let out = shift(&v, &input, 96000, 16);
        assert_eq!(out, shift(&v, &input, 96000, 128));
        let reference = v[6..].as_chunks::<2>().0;
        assert_eq!(probes.len(), reference.len());
        for (&i, stereo) in probes.iter().zip(reference) {
            for ch in 0..2 {
                let actual = out[2 * i + ch] * 32768.;
                assert!(
                    (actual - stereo[ch]).abs() <= 1.,
                    "model {}, frame {i}, lane {ch}: {actual} vs {}",
                    v[0],
                    stereo[ch]
                );
            }
        }
    }
}

#[test]
fn shifting_a_tone_produces_complementary_sidebands_at_host_rates() {
    for rate in [44100, 48000, 96000] {
        let angle = std::f64::consts::TAU / rate as f64;
        for mode in [1., 4.] {
            let input: Vec<_> = (0..rate / 4)
                .flat_map(|i| {
                    [
                        if mode == 4. {
                            (angle * 256. * i as f64).sin() as f32 * 0.5
                        } else {
                            0.
                        },
                        (angle * 1024. * i as f64).sin() as f32 * 0.5,
                    ]
                })
                .collect();
            let out = shift(&[mode, 0.9, 0., 1., 0., 1.], &input, rate, 64);
            let magnitude = |ch, hz: f64| {
                let (mut re, mut im) = (0., 0.);
                for (i, pair) in out.as_chunks::<2>().0.iter().enumerate().skip(rate / 8) {
                    let (s, c) = (angle * hz * i as f64).sin_cos();
                    re += c * f64::from(pair[ch]);
                    im += s * f64::from(pair[ch]);
                }
                re.hypot(im)
            };
            let upper = [magnitude(0, 1280.), magnitude(1, 1280.)];
            let lower = [magnitude(0, 768.), magnitude(1, 768.)];
            assert!(
                upper[0] > 20. * lower[0] && lower[1] > 20. * upper[1],
                "rate {rate}, mode {mode}, upper {upper:?}, lower {lower:?}"
            );
        }
    }
}

#[test]
fn original_panel_drives_carriers_and_morphs_through_the_vocoder() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let positions = [0., 1.4, 2.5, 3.3, 4.7, 5.45, 5.58, 5.65, 6.8, 8.];
    let input: Vec<_> = (0..7744)
        .flat_map(|n| {
            [
                ((n * 1237 + n / 7) % 32749 - 16374) as f32 / 32768.,
                ((n * 877 + n / 19) % 28672 - 14336) as f32 / 32768.,
            ]
        })
        .collect();
    for patch in 0..10 {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: 96000.,
            block_size: 32,
            input_channels: 2,
            output_channels: 2,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.warps")
            .unwrap();
        for (name, v) in [
            ("input_carrier", 2.),
            ("input_modulator", 3.),
            ("panel_algorithm", positions[patch]),
            ("carrier_shape", (patch % 4) as f32),
            ("carrier_drive", 0.73),
            ("modulator_drive", 0.81),
            ("timbre", 0.64),
            ("frequency", 220.),
        ] {
            let i = def.param_index(name).unwrap();
            def.params[i].default = v;
        }
        let changes = [
            ("panel_algorithm", positions[(patch + 3) % 10]),
            ("carrier_shape", ((patch + 1) % 4) as f32),
            ("timbre", 0.23),
            ("frequency", 440.),
            ("modulator_drive", 0.57),
        ]
        .map(|(name, v)| (def.param_index(name).unwrap(), v));
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.warps", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut out = vec![0.; input.len()];
        let boundary = 2 * 3840;
        world.fill_duplex(&mut out[..boundary], 2, &input[..boundary], 2);
        for (i, v) in changes {
            host.set_control(node, i, v).unwrap();
        }
        world.fill_duplex(&mut out[boundary..], 2, &input[boundary..], 2);
        while let Some(e) = events.poll() {
            assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
        }
        let mut probes = 0;
        for row in include_str!("../reference/warps_panel.txt").lines() {
            let v: Vec<i32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
            if v[0] as usize != patch {
                continue;
            }
            probes += 1;
            for ch in 0..2 {
                let actual = (out[(v[1] as usize + 60) * 2 + ch] * 32768.).round() as i32;
                assert!(
                    (actual - v[2 + ch]).abs() <= 3,
                    "patch {patch} frame {} ch {ch}: {actual} vs {}",
                    v[1],
                    v[2 + ch]
                );
            }
        }
        assert_eq!(probes, 65);
    }
}
