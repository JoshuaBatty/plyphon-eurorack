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
