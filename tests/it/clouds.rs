use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

const FREEZE: usize = 65_536;
const TRANSPOSE: usize = FREEZE + 512;
const THAW: usize = FREEZE + 2048;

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
