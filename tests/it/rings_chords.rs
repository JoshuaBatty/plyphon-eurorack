use super::collection::render_at;
use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn chord_audio(chord: u8, internal: bool) -> Vec<f32> {
    let mut input = [0.; 3072];
    input[96] = if internal { 1. } else { 0.5 };
    input[1560] = if internal { 1. } else { -0.35 };
    let silent_bus = if internal {
        "input_excitation"
    } else {
        "input_strum"
    };
    render_at(
        "eurorack.rings",
        &[
            ("model", 3.),
            ("structure", f32::from(chord) * 0.1),
            ("sympathetic_exciter", f32::from(internal)),
            (silent_bus, 8.),
        ],
        &input,
        2,
        48000.,
        16,
    )
}

#[test]
fn both_pickups_follow_the_upstream_plucks_and_external_impulses_for_each_chord() {
    let frames = [104, 318, 557, 1000, 1512, 1793, 2501, 3021];
    let reference = include_str!("../reference/rings_chords.txt");
    assert_eq!(reference.lines().count(), 23);
    for row in reference.lines().skip(1) {
        let mut fields = row.split_whitespace();
        let chord: u8 = fields.next().unwrap().parse().unwrap();
        let internal = fields.next().unwrap() == "1";
        let out = chord_audio(chord, internal);
        for lane in 0..2 {
            let rms = (out
                .iter()
                .skip(lane)
                .step_by(2)
                .map(|&x| f64::from(x).powi(2))
                .sum::<f64>()
                / 3072.)
                .sqrt() as f32;
            for actual in frames
                .map(|frame| out[frame * 2 + lane])
                .into_iter()
                .chain([rms])
            {
                let expected: f32 = fields.next().unwrap().parse().unwrap();
                assert!(
                    (actual - expected).abs() < 1e-6,
                    "chord {chord}, internal {internal}, lane {lane}: {actual} vs {expected}"
                );
            }
        }
        assert!(fields.next().is_none());
    }
}

fn change_structure(values: &[f32], rate: f64, block: usize) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: rate,
        block_size: block,
        input_channels: 1,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.rings")
        .unwrap();
    for (key, val) in [
        ("model", 3.),
        ("input_excitation", 2.),
        ("input_strum", 8.),
        ("sympathetic_exciter", 0.),
    ] {
        let index = def.param_index(key).unwrap();
        def.params[index].default = val;
    }
    let structure = def.param_index("structure").unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.rings", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut out = vec![0.; values.len() * 768];
    let mut input = [0.; 384];
    input[41] = 0.5;
    for (&value, chunk) in values.iter().zip(out.as_chunks_mut::<768>().0) {
        host.set_control(node, structure, value).unwrap();
        world.fill_duplex(chunk, 2, &input, 1);
    }
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
    out
}

#[test]
fn live_structure_edits_hold_chords_in_the_deadband_at_different_host_rates() {
    let moving = [0.0, 0.059, 0.061, 0.051, 0.041, 0.039, 1., 0.941, 0.939];
    let chords = [0.0, 0.0, 0.1, 0.1, 0.1, 0.0, 1., 1., 0.9];
    for rate in [44100., 48000., 96000.] {
        let expected = change_structure(&chords, rate, 16);
        assert!(expected.iter().any(|x| x.abs() > 0.01));
        for block in [16, 128] {
            assert_eq!(change_structure(&moving, rate, block), expected);
        }
    }
}
