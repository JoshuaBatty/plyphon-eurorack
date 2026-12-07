#[test]
fn factory_synth_matches_both_channels_of_the_original_dry_voice_and_reverb() {
    let probes = [
        0, 1, 11, 27, 143, 598, 600, 703, 1199, 1535, 2191, 4093, 6973, 12023,
    ];
    for row in include_str!("../reference/beads_synth.txt").lines() {
        let v: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let q = v[0] as usize;
        let params = [
            ("source", 3.),
            ("density", 0.),
            ("time", 0.37),
            ("wave_drift", 0.7),
            ("pitch", -7.125),
            ("mix", 0.25),
            ("wave_bank", if q == 0 { 0. } else { 11. }),
            ("reverb", if q % 2 == 1 { 0.9 } else { 0. }),
            ("wave_quality", v[0]),
        ];
        for (rate, hold) in [(48000., 1), (96000., 2)] {
            let input = vec![0.; 12288 * hold];
            let output = render_at("eurorack.beads", &params, &input, 2, rate, 64);
            assert_eq!(
                output,
                render_at("eurorack.beads", &params, &input, 2, rate, 16)
            );
            for (i, target) in probes.iter().zip(v[1..].as_chunks::<2>().0) {
                for ch in 0..2 {
                    let actual = output[i * hold * 2 + ch];
                    assert!(
                        (actual - target[ch]).abs() < 0.00004,
                        "quality {q}, sample {i}, channel {ch}: {actual} vs {}",
                        target[ch]
                    );
                }
            }
        }
    }
}

use super::collection::render_at;
use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

#[test]
fn factory_mix_routes_the_seeded_grains_at_the_wet_endpoint() {
    let mut seed = vec![0.; 4096];
    seed[300] = 1.;
    let params = [("source", 3.), ("mix", 1.), ("reverb", 0.), ("density", 0.)];
    let wet = render_at("eurorack.beads", &params, &seed, 2, 48000., 64);
    let mut grain_params = params;
    grain_params[0].1 = 2.;
    let grains = render_at("eurorack.beads", &grain_params, &seed, 2, 48000., 64);
    assert!(wet[..600].iter().all(|&x| x == 0.));
    assert!(wet.iter().any(|&x| x.abs() > 0.1));
    assert!(wet.iter().zip(grains).all(|(a, b)| (a - b).abs() < 0.00001));
}

#[test]
fn native_seed_allocator_matches_factory_grains_with_stealing_and_freeze() {
    let probes = [
        8, 19, 117, 379, 1001, 2241, 3489, 4907, 6179, 8181, 8249, 10579, 11357, 12241, 14533,
        17117, 20479, 24173, 28567, 31711,
    ];
    for (patch, row) in include_str!("../reference/beads_allocator.txt")
        .lines()
        .enumerate()
    {
        let v: Vec<f32> = row.split_whitespace().map(|x| x.parse().unwrap()).collect();
        for (hold, block) in [(1, 16), (2, 64)] {
            let (mut host, mut events, mut world) = plyphon::engine(Options {
                sample_rate: 48000. * hold as f64,
                block_size: block,
                input_channels: 1,
                output_channels: 2,
                ..Default::default()
            });
            register(host.registry_mut());
            let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
                .unwrap()
                .into_iter()
                .find(|(d, _, _)| d.name == "eurorack.beads")
                .unwrap();
            for (name, value) in [
                ("input_seed", 2.),
                ("source", 3.),
                ("seed_mode", v[0]),
                ("seed_mono", f32::from(patch == 1)),
                ("size", v[1]),
                ("density", v[2]),
                ("seed_sync", v[3]),
                ("wave_drift", v[4]),
                ("scatter", v[4]),
                ("time", if patch == 6 { 0. } else { 0.28 }),
                ("pitch", if patch == 6 { 0. } else { 3.125 }),
                ("shape", if patch == 6 { 0. } else { 0.61 }),
                ("mix", if patch == 2 { 1. } else { 0.65 }),
                ("reverb", 0.31),
            ] {
                let i = def.param_index(name).unwrap();
                def.params[i].default = value;
            }
            let freeze = def.param_index("freeze").unwrap();
            host.add_synthdef(def);
            let node = host
                .synth_new("eurorack.beads", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            let frames = 32768 * hold;
            let input: Vec<_> = (0..frames)
                .map(|i| {
                    let n = i / hold;
                    f32::from(if patch == 6 {
                        n >= 7 && (n - 7) % 367 < 5
                    } else if patch == 2 || patch == 3 {
                        (7..27500).contains(&n)
                    } else {
                        n >= 7
                            && if n < 16384 {
                                (n - 7) % 101 < 4
                            } else {
                                (n - 16384) % 1317 < 17
                            }
                    })
                })
                .collect();
            let mut out = vec![0.; frames * 2];
            for (from, to) in [(0, 8192), (8192, 11264), (11264, 32768)] {
                if from != 0 {
                    host.set_control(node, freeze, f32::from(from == 8192))
                        .unwrap();
                }
                world.fill_duplex(
                    &mut out[from * hold * 2..to * hold * 2],
                    2,
                    &input[from * hold..to * hold],
                    1,
                );
            }
            while let Some(e) = events.poll() {
                assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
            }
            for (i, reference) in probes.iter().zip(v[5..].as_chunks::<2>().0) {
                for ch in 0..2 {
                    let error = (out[i * hold * 2 + ch] - reference[ch]).abs();
                    assert!(
                        error < 0.00004,
                        "patch {patch}, frame {i}, channel {ch}, hold {hold}: error {error}"
                    );
                }
            }
        }
    }
}

#[test]
fn changing_the_allocator_preserves_the_dry_factory_voice_with_drift() {
    let input: Vec<_> = (0..32768).map(|i| f32::from((i % 193) < 42)).collect();
    let mut controls = [
        ("source", 3.),
        ("seed_mode", 0.),
        ("mix", 0.),
        ("wave_drift", 0.9),
        ("density", 60.),
        ("reverb", 0.64),
    ];
    for rate in [44100., 48000., 96000.] {
        controls[1].1 = 0.;
        let expected = render_at("eurorack.beads", &controls, &input, 2, rate, 64);
        for mode in [1., 2., 3., 4.] {
            controls[1].1 = mode;
            assert_eq!(
                expected,
                render_at("eurorack.beads", &controls, &input, 2, rate, 16)
            );
        }
    }
}

#[test]
fn regular_grains_at_44100_follow_the_native_clock() {
    let p = [
        ("source", 3.),
        ("seed_mode", 2.),
        ("input_seed", 2.),
        ("density", 57.25),
        ("mix", 0.8),
    ];
    let native = render_at("eurorack.beads", &p, &vec![1.; 9216], 2, 48000., 64);
    let host = render_at("eurorack.beads", &p, &vec![1.; 8192], 2, 44100., 32);
    for (i, frame) in host.as_chunks::<2>().0.iter().enumerate() {
        let start = i * 48000;
        let end = start + 48000;
        for ch in 0..2 {
            let expected = (start / 44100..=(end - 1) / 44100)
                .map(|j| {
                    let width = end.min((j + 1) * 44100) - start.max(j * 44100);
                    f64::from(native[2 * j + ch]) * width as f64
                })
                .sum::<f64>()
                / 48000.;
            assert!((frame[ch] - expected as f32).abs() < 1e-6);
        }
    }
}

fn render_grains(p: &[f32], block_size: usize) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: f64::from(p[2]),
        block_size,
        input_channels: 1,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.beads")
        .unwrap();
    let [bank, quality, _, pitch, time, scatter] = p[..6].try_into().unwrap();
    for (name, value) in [
        ("input_seed", 2.),
        ("source", 2.),
        ("size", 0.03),
        ("density", 0.),
        ("shape", 0.62),
        ("mix", 1.),
        ("reverb", 0.),
        ("wave_bank", bank),
        ("wave_quality", quality),
        ("pitch", pitch),
        ("time", time),
        ("scatter", scatter),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    let edits = [
        ("freeze", 1.),
        ("wave_bank", (bank + 1.) % 12.),
        ("wave_quality", (quality + 1.) % 4.),
        ("pitch", 3.),
        ("time", 0.78),
    ]
    .map(|(n, v)| (def.param_index(n).unwrap(), v));
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.beads", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut seeds = [0.; 4096];
    for i in [7, 319, 641] {
        seeds[i] = 1.;
    }
    let mut out = vec![0.; 8192];
    for (start, end) in [(0, 256), (256, 512), (512, 4096)] {
        if start == 256 {
            for &(index, value) in &edits {
                host.set_control(node, index, value).unwrap();
            }
        } else if start == 512 {
            host.set_control(node, edits[0].0, 0.).unwrap();
        }
        world.fill_duplex(&mut out[2 * start..2 * end], 2, &seeds[start..end], 1);
    }
    while let Some(event) = events.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{event:?}"
        );
    }
    out
}

#[test]
fn factory_grains_keep_their_wave_pitch_and_envelope_through_freeze_and_bank_edits() {
    let probes = [
        7, 19, 67, 159, 255, 256, 318, 321, 395, 511, 512, 623, 642, 701, 899, 1217, 1511, 1855,
        2181, 2789, 3201, 4095,
    ];
    for row in include_str!("../reference/beads_wavetable.txt").lines() {
        let values: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let out = render_grains(&values, 16);
        assert_eq!(out, render_grains(&values, 128));
        let stereo = values[6..].as_chunks::<2>().0;
        assert_eq!(stereo.len(), probes.len());
        let bank = values[0];
        for (&i, expected) in probes.iter().zip(stereo) {
            for (ch, &target) in expected.iter().enumerate() {
                let actual = out[2 * i + ch];
                assert!(
                    (actual - target).abs() < 0.00002,
                    "bank {bank}, frame {i}, channel {ch}: {actual} vs {target}"
                );
            }
        }
    }
}

#[test]
fn first_factory_wave_tracks_the_root_and_octave_at_host_rates() {
    for rate in [44100, 48000, 96000] {
        let mut seed = vec![0.; rate];
        seed[1] = 1.;
        for pitch in [0., 12.] {
            let out = render_at(
                "eurorack.beads",
                &[
                    ("source", 2.),
                    ("size", 1.),
                    ("shape", 0.),
                    ("scatter", 0.),
                    ("density", 0.),
                    ("time", 0.),
                    ("pitch", pitch),
                    ("reverb", 0.),
                    ("mix", 1.),
                ],
                &seed,
                2,
                rate as f64,
                64,
            );
            let half_second = &out.as_chunks::<2>().0[rate / 8..rate / 8 + rate / 2];
            let cycles = half_second
                .windows(2)
                .filter(|w| w[0][0] <= 0. && w[1][0] > 0.)
                .count();
            let hz = if pitch == 0. { 130.81 } else { 261.62 };
            assert!((cycles as f32 - hz * 0.5).abs() < 1.);
        }
    }
}

#[test]
fn native_record_media_match_the_stereo_feedback_and_tape_modulation() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let input: Vec<_> = (0..36096)
        .flat_map(|n| {
            [
                ((n * 7 + n / 19) % 1021 - 510) as f32 / 1024.,
                ((n * 19 + n / 53) % 509 - 254) as f32 / 512.,
                f32::from(n >= 7 && (n - 7) % 373 < 4),
            ]
        })
        .collect();
    for patch in 0..8 {
        let quality = 1 + patch % 4;
        let rate = [48000., 32000., 48000., 24000.][quality - 1];
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: rate,
            block_size: 32,
            input_channels: 3,
            output_channels: 2,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.beads")
            .unwrap();
        for (name, x) in [
            ("input_left", 2.),
            ("input_right", 3.),
            ("input_seed", 4.),
            ("record_quality", quality as f32),
            ("record_mono", f32::from(patch >= 4)),
            ("seed_mode", 1.),
            ("time", 0.005),
            ("pitch", 3.125),
            ("size", if patch % 2 == 1 { 0.28 } else { 0.7 }),
            ("shape", 0.57),
            ("scatter", 0.),
            ("feedback", 0.84),
            ("reverb", 0.31),
            ("mix", 0.77),
        ] {
            let i = def.param_index(name).unwrap();
            def.params[i].default = x;
        }
        let freeze = def.param_index("freeze").unwrap();
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.beads", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut out = vec![0.; 36096 * 2];
        for (start, end) in [(0, 18432), (18432, 21504), (21504, 36096)] {
            host.set_control(node, freeze, f32::from(start == 18432))
                .unwrap();
            world.fill_duplex(
                &mut out[start * 2..end * 2],
                2,
                &input[start * 3..end * 3],
                3,
            );
        }
        while let Some(e) = events.poll() {
            assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
        }
        let mut checked = 0;
        for row in include_str!("../reference/beads_record.txt").lines() {
            let v: Vec<f32> = row.split_whitespace().map(|x| x.parse().unwrap()).collect();
            if v[0] as usize != patch {
                continue;
            }
            checked += 1;
            let n = v[1] as usize;
            for ch in 0..2 {
                let a = out[(n + 12) * 2 + ch];
                assert!(
                    (a - v[ch + 2]).abs() < 0.00015,
                    "patch {patch} frame {n} channel {ch}: {a} vs {}",
                    v[ch + 2]
                );
            }
        }
        assert_eq!(checked, 84);
    }
}

#[test]
fn size_endpoint_clocks_live_and_frozen_multitap_delays() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    for (patch, sr) in [48000, 32000, 48000, 24000].into_iter().enumerate() {
        let end = (sr * 4 + 64) as usize;
        let input: Vec<_> = (0..end as i32)
            .flat_map(|n| {
                [
                    ((n * 7 + n / 19) % 1021 - 510) as f32 / 2048.,
                    ((n * 19 + n / 53) % 509 - 254) as f32 / 1024.,
                    f32::from(n >= sr * 2 && n % (if n < sr * 3 { 1777 } else { 2221 }) < 7),
                ]
            })
            .collect();
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: sr as f64,
            block_size: 32,
            input_channels: 3,
            output_channels: 2,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.beads")
            .unwrap();
        let free = patch % 2 == 1;
        for (name, x) in [
            ("input_left", 2.),
            ("input_right", 3.),
            ("input_seed", 4.),
            ("record_quality", (patch + 1) as f32),
            ("record_mono", f32::from(patch == 2)),
            ("time", 0.18),
            ("size", 1.),
            ("pitch", if patch == 0 { 0. } else { 5.125 }),
            ("shape", if free { 0.61 } else { 0.14 }),
            ("scatter", 0.),
            ("density", if free { 0.32 * 80. } else { 0.68 * 80. }),
            ("seed_mode", 1.),
            ("delay_clock", 0.),
            ("delay_bandwidth", if patch < 2 { 0.3 } else { 0.82 }),
            ("reverb", 0.21),
            ("mix", 0.),
            ("feedback", 0.),
        ] {
            let k = def.param_index(name).unwrap();
            def.params[k].default = x;
        }
        let [freeze, mix, feedback, clock] =
            ["freeze", "mix", "feedback", "delay_clock"].map(|name| def.param_index(name).unwrap());
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.beads", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut out = vec![0.; end * 2];
        let sr = sr as usize;
        let wet_start = (2 * sr).div_ceil(96) * 96;
        let free_start = (7 * sr / 4).div_ceil(96) * 96;
        let boundaries = [0, free_start, wet_start, 3 * sr, 3 * sr + 3456, end];
        for br in boundaries.windows(2) {
            let start = br[0];
            let end = br[1];
            if start == free_start {
                host.set_control(node, clock, f32::from(free)).unwrap();
            }
            if start == wet_start {
                host.set_control(node, mix, 0.9).unwrap();
                host.set_control(node, feedback, 0.65).unwrap();
            }
            host.set_control(node, freeze, f32::from(start == 3 * sr))
                .unwrap();
            world.fill_duplex(
                &mut out[start * 2..end * 2],
                2,
                &input[start * 3..end * 3],
                3,
            );
        }
        while let Some(e) = events.poll() {
            assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
        }
        let mut checked = 0;
        for line in include_str!("../reference/beads_delay.txt").lines() {
            let v: Vec<f32> = line
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            if v[0] as usize != patch {
                continue;
            }
            checked += 1;
            let n = v[1] as usize;
            for ch in 0..2 {
                let a = out[(n + 12) * 2 + ch];
                assert!(
                    (a - v[2 + ch]).abs() < 0.0002,
                    "patch {patch} frame {n} ch {ch}: {a} vs {}",
                    v[2 + ch]
                );
            }
        }
        assert!(checked >= 54);
    }
}
