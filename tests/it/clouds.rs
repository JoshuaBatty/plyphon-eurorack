use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

const FREEZE: usize = 65_536;
const TRANSPOSE: usize = FREEZE + 512;
const THAW: usize = FREEZE + 2048;

#[test]
fn spectral_textures_follow_the_stereo_phase_vocoder_through_freeze() {
    let probes = [
        2049, 3127, 4719, 5331, 6893, 8113, 9327, 10531, 12057, 13301, 14777, 15853, 17011, 19331,
        21377, 23111, 24897, 26937, 29137, 31111,
    ];
    for (patch, row) in include_str!("../reference/clouds_spectral.txt")
        .lines()
        .enumerate()
    {
        let v: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        for (hold, block) in [(1, 32), (1, 128), (3, 64)] {
            let (mut host, mut events, mut world) = plyphon::engine(Options {
                sample_rate: 32000. * hold as f64,
                block_size: block,
                input_channels: 3,
                output_channels: 2,
                ..Default::default()
            });
            register(host.registry_mut());
            let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
                .unwrap()
                .into_iter()
                .find(|(d, _, _)| d.name == "eurorack.clouds")
                .unwrap();
            for (name, value) in [
                ("input_left", 2.),
                ("input_right", 3.),
                ("input_trigger", 4.),
                ("playback", 3.),
                ("position", 0.375),
                ("size", v[0]),
                ("density", v[1]),
                ("pitch", v[2]),
                ("texture", v[3]),
                ("mix", 1.),
            ] {
                let index = def.param_index(name).unwrap();
                def.params[index].default = value;
            }
            let freeze = def.param_index("freeze").unwrap();
            host.add_synthdef(def);
            let node = host
                .synth_new("eurorack.clouds", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            let frames = 32768 * hold;
            let input: Vec<_> = (0..frames)
                .flat_map(|i| {
                    let n = (i / hold) as i32;
                    [
                        if n < 16384 {
                            ((n * 7 + n / 19) % 1021 - 510) as f32 / 2048.
                        } else {
                            0.
                        },
                        if n < 16384 {
                            ((n * 19 + n / 53) % 509 - 254) as f32 / 1024.
                        } else {
                            0.
                        },
                        f32::from(
                            (patch == 2 && (20480..24576).contains(&n))
                                || (patch == 3 && (n / 1024) % 2 == 1),
                        ),
                    ]
                })
                .collect();
            let mut out = vec![0.; frames * 2];
            let half = frames / 2;
            world.fill_duplex(&mut out[..half * 2], 2, &input[..half * 3], 3);
            host.set_control(node, freeze, 1.).unwrap();
            world.fill_duplex(&mut out[half * 2..], 2, &input[half * 3..], 3);
            while let Some(e) = events.poll() {
                assert!(!matches!(e, plyphon::Event::SynthFailed { .. }), "{e:?}");
            }
            for (i, target) in probes.iter().zip(v[4..].as_chunks::<2>().0) {
                for ch in 0..2 {
                    let actual = out[i * hold * 2 + ch];
                    assert!(
                        (actual - target[ch]).abs() <= 0.000123,
                        "patch {patch}, hold {hold}, frame {i}, channel {ch}: {actual} vs {}",
                        target[ch]
                    );
                }
            }
        }
    }
}

fn scenario(block_size: usize, start_granular: bool, playback: u8) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 32000.,
        block_size,
        input_channels: 3,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.clouds")
        .unwrap();
    for (name, value) in [
        ("input_left", 2.),
        ("input_right", 3.),
        ("input_trigger", 4.),
        ("position", 0.0625),
        ("size", 0.125),
        ("pitch", 12.),
        ("mix", 1.),
        ("density", 0.),
        (
            "playback",
            if start_granular { 0. } else { playback.into() },
        ),
    ] {
        let index = def.param_index(name).unwrap();
        def.params[index].default = value;
    }
    let freeze = def.param_index("freeze").unwrap();
    let pitch = def.param_index("pitch").unwrap();
    let mode = def.param_index("playback").unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.clouds", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let frames = if playback == 2 {
        FREEZE + 16_384
    } else {
        68_096
    };
    let input: Vec<_> = (0..frames as i32)
        .flat_map(|i| {
            [
                ((i * 7 + i / 19) % 1021 - 510) as f32 / 1024.,
                ((i * 19 + i / 53) % 509 - 254) as f32 / 512.,
                f32::from([FREEZE + 1024, FREEZE + 1373, FREEZE + 1722].contains(&(i as usize))),
            ]
        })
        .collect();
    let mut output = vec![0.; frames * 2];
    for (start, end) in [
        (0, FREEZE),
        (FREEZE, TRANSPOSE),
        (TRANSPOSE, THAW),
        (THAW, frames),
    ] {
        if start == FREEZE {
            host.set_control(node, freeze, 1.).unwrap();
            host.set_control(node, mode, playback.into()).unwrap();
        } else if start == TRANSPOSE {
            host.set_control(node, pitch, -5.1234).unwrap();
        } else if start == THAW && playback == 1 {
            host.set_control(node, freeze, 0.).unwrap();
        }
        world.fill_duplex(
            &mut output[2 * start..2 * end],
            2,
            &input[3 * start..3 * end],
            3,
        );
    }
    while let Some(event) = events.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{event:?}"
        );
    }
    output
}

fn check_reference(out: &[f32], reference: &str) {
    for row in reference.lines() {
        let mut columns = row.split_whitespace();
        let frame: usize = columns.next().unwrap().parse().unwrap();
        for ch in 0..2 {
            let expected: f32 = columns.next().unwrap().parse().unwrap();
            let observed = out[2 * frame + ch];
            assert!(
                (expected - observed).abs() < 0.00001,
                "frame {frame}, channel {ch}: {observed} vs {expected}"
            );
        }
    }
}

#[test]
fn frozen_stretch_aligns_stereo_windows_through_pitch_changes_and_triggers() {
    let out = scenario(32, true, 2);
    check_reference(
        &out[2 * FREEZE..],
        include_str!("../reference/clouds_stretch.txt"),
    );
    assert_eq!(out, scenario(128, true, 2));
}

#[test]
fn live_stretch_transposes_a_recording_at_host_rates() {
    use super::collection::render_configured;
    for (rate, block) in [(32000, 32), (44100, 16), (48000, 64), (96000, 128)] {
        let input: Vec<_> = (0..rate)
            .flat_map(|i| {
                let phase = std::f32::consts::TAU * 220. * i as f32 / rate as f32;
                [0.4 * phase.sin(), 0.]
            })
            .collect();
        let out = render_configured(
            "eurorack.clouds",
            &[
                ("playback", 2.),
                ("position", 0.),
                ("size", 0.8),
                ("pitch", 12.),
                ("mix", 1.),
                ("input_trigger", 3.),
            ],
            &input,
            2,
            2,
            rate as f64,
            block,
        );
        let last_half = &out.as_chunks::<2>().0[rate / 2..];
        let periods = last_half
            .windows(2)
            .filter(|p| p[0][0] <= 0. && p[1][0] > 0.)
            .count();
        assert!(
            (218..=222).contains(&periods),
            "{periods} periods at {rate} Hz"
        );
        assert!(last_half.iter().any(|s| s[0] > 0.38));
    }
}

#[test]
fn live_delay_frozen_pitch_and_tapped_splices_match_the_clouds_player() {
    let out = scenario(32, false, 1);
    check_reference(&out, include_str!("../reference/clouds_loop.txt"));
    assert_eq!(out, scenario(128, false, 1));
    // Freeze the same recording while changing from grains to delay.
    let switched = scenario(64, true, 1);
    assert_eq!(
        &switched[2 * FREEZE..2 * (FREEZE + 1024)],
        &out[2 * FREEZE..2 * (FREEZE + 1024)]
    );
}

#[test]
fn live_echo_time_and_position_slew_follow_seconds_at_each_host_rate() {
    use super::collection::render_configured;

    for (rate, block) in [(32000, 32), (44100, 16), (48000, 64), (96000, 128)] {
        let mut input = vec![0.; rate * 2 * 2];
        input[rate * 2] = 0.5;
        let output = render_configured(
            "eurorack.clouds",
            &[
                ("playback", 1.),
                ("position", 0.25),
                ("mix", 1.),
                ("input_trigger", 3.),
            ],
            &input,
            2,
            2,
            rate as f64,
            block,
        );
        let (peak_frame, peak) = output
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a[0].abs().total_cmp(&b[0].abs()))
            .unwrap();
        // The original delay approaches its target with a 625 ms time constant.
        let mut time = 1.5_f64;
        for _ in 0..8 {
            time = 1. + (2. - 0.002) * 0.25 * (1. - (-1.6 * time).exp()) + 2. / rate as f64;
        }
        assert!(peak[0].abs() > 0.24);
        assert!(
            (peak_frame as f64 / rate as f64 - time).abs() < 0.0005,
            "rate {rate}, frame {peak_frame}"
        );
    }
}

#[test]
fn original_room_matches_the_modulated_stereo_decay() {
    let input: Vec<_> = (0..32000)
        .flat_map(|i| {
            if i < 6000 {
                [
                    ((i * 7 + i / 19) % 1021 - 510) as f32 / 1024.,
                    ((i * 19 + i / 53) % 509 - 254) as f32 / 512.,
                ]
            } else {
                [0.; 2]
            }
        })
        .collect();
    for block in [16, 64] {
        let out = super::collection::render_configured(
            "eurorack.clouds",
            &[
                ("input_right", 3.),
                ("input_trigger", 4.),
                ("playback", 1.),
                ("position", 0.),
                ("reverb", 0.85),
                ("original_reverb", 1.),
                ("mix", 1.),
            ],
            &input,
            2,
            2,
            32000.,
            block,
        );
        check_reference(&out, include_str!("../reference/clouds_room.txt"));
    }
}

#[test]
fn four_tape_media_follow_the_grains_live_pitch_filters_and_freeze_feedback() {
    let frames = 96032;
    let fixture = include_str!("../reference/clouds_tape.txt");
    for mode in [0, 1] {
        let input: Vec<_> = (0..frames)
            .flat_map(|i| {
                [
                    (((i * 7 + i / 19) % 1021 - 510) * 16) as f32 / 32768.,
                    (((i * 19 + i / 53) % 509 - 254) * 24) as f32 / 32768.,
                    f32::from(i % 1536 == 0 && mode == 0),
                ]
            })
            .collect();
        for quality in 1..=4 {
            let (mut host, mut events, mut world) = plyphon::engine(Options {
                sample_rate: 32000.,
                block_size: 32,
                input_channels: 3,
                output_channels: 2,
                ..Default::default()
            });
            register(host.registry_mut());
            let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
                .unwrap()
                .into_iter()
                .find(|(d, _, _)| d.name == "eurorack.clouds")
                .unwrap();
            for (name, v) in [
                ("input_left", 2.),
                ("input_right", 3.),
                ("input_trigger", 4.),
                ("playback", mode as f32),
                ("tape_quality", quality as f32),
                ("position", 0.0625),
                ("size", 0.125),
                ("pitch", 7.),
                ("texture", if mode == 0 { 0.9 } else { 0.638 }),
                ("density", 0.13 * 80.),
                ("spread", 0.375),
                ("feedback", 0.45),
                ("mix", 1.),
            ] {
                let ix = def.param_index(name).unwrap();
                def.params[ix].default = v;
            }
            let freeze = def.param_index("freeze").unwrap();
            host.add_synthdef(def);
            let node = host
                .synth_new("eurorack.clouds", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            let mut out = vec![0.; frames as usize * 2];
            for (start, end) in [(0, 65536), (65536, 73728), (73728, frames as usize)] {
                host.set_control(node, freeze, f32::from(start == 65536))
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
            let mut probes = 0;
            for line in fixture.lines() {
                let vals: Vec<f32> = line
                    .split_whitespace()
                    .map(|s| s.parse().unwrap())
                    .collect();
                if vals[0] as i32 != mode || vals[1] as i32 != quality {
                    continue;
                }
                probes += 1;
                let n = vals[2] as usize;
                for ch in 0..2 {
                    let actual = out[(n + 32) * 2 + ch];
                    let expected = vals[3 + ch];
                    assert!((actual-expected).abs()<0.00004,"mode {mode} quality {quality} frame {n} channel {ch}: {actual} vs {expected}");
                }
            }
            assert_eq!(probes, 97);
        }
    }
}
