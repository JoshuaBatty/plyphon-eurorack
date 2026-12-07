use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn render(model: f32, level_patched: bool, rate: f64, block: usize, frames: usize) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: rate,
        block_size: block,
        input_channels: 2,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.plaits")
        .unwrap();
    for (key, value) in [
        ("model", model),
        ("input_lpg", 2.),
        ("input_level", if level_patched { 3. } else { -1. }),
        ("lpg_mode", 1.),
        ("frequency", 220.),
        ("harmonics", 0.33),
        ("timbre", 0.47),
        ("morph", 0.58),
        ("lpg_colour", 0.65),
        ("decay", 0.4),
    ] {
        let index = def.param_index(key).unwrap();
        def.params[index].default = value;
    }
    host.add_synthdef(def);
    host.synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let input = (0..frames)
        .flat_map(|i| {
            let gate =
                (24..228).contains(&i) || (612..1008).contains(&i) || (1548..1680).contains(&i);
            let level = match i {
                0..36 => 0.,
                36..528 => 0.18,
                528..1200 => 0.83,
                1200..1944 => 0.36,
                _ => 0.,
            };
            [if gate { 1. } else { 0. }, level]
        })
        .collect::<Vec<_>>();
    let mut out = vec![0.; frames * 2];
    world.fill_duplex(&mut out, 2, &input, 2);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
    out
}

#[test]
fn simultaneous_level_and_gate_match_native_velocity_lpg_and_note_release() {
    let mut reference = include_str!("../reference/plaits_level.txt")
        .split_whitespace()
        .map(|s| s.parse::<i16>().unwrap());
    for model in [18., 7., 4.] {
        let audio = render(model, true, 47872.34, 64, 3072);
        let unpatched = render(model, false, 47872.34, 64, 3072);
        assert!(audio
            .iter()
            .zip(&unpatched)
            .any(|(a, b)| (a - b).abs() > 0.001));
        for frame in [
            24, 72, 105, 248, 417, 550, 659, 731, 915, 1053, 1415, 1623, 1728, 2025, 3053,
        ] {
            for lane in 0..2 {
                let native = (1. - f32::from(reference.next().unwrap())) / 32767.;
                let error = (audio[2 * frame + lane] / 0.35 - native).abs();
                assert!(error < 1.1 / 32767., "{model} at {frame}:{lane}: {error}");
            }
        }
    }
    assert!(reference.next().is_none());
    for rate in [44100., 96000.] {
        for model in [18., 7., 4.] {
            assert_eq!(
                render(model, true, rate, 16, 3072),
                render(model, true, rate, 64, 3072)
            );
        }
    }
}
