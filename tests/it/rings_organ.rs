use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn render(rate: f64, block: usize) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: rate,
        block_size: block,
        input_channels: 3,
        output_channels: 2,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.rings")
        .unwrap();
    for (name, value) in [
        ("input_excitation", 2.),
        ("input_strum", 3.),
        ("input_note", 4.),
        ("model", 6.),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    let indices = [
        "string_synth_fx",
        "polyphony",
        "structure",
        "position",
        "brightness",
        "damping",
    ]
    .map(|key| def.param_index(key).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.rings", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let input: Vec<_> = (0..3840)
        .flat_map(|i| {
            [
                if i % 384 == 101 { 0.75 } else { 0. },
                f32::from(i % 384 == 96),
                ((i / 384) % 5) as f32 - 2.,
            ]
        })
        .collect();
    let mut out = vec![0.; 3840 * 2 * 6];
    for (mode, page) in out.chunks_mut(7680).enumerate() {
        let values = [
            mode as f32,
            [1., 3., 4., 2., 1., 4.][mode],
            mode as f32 * 0.2,
            if mode % 2 == 1 { 0.95 } else { 0.35 },
            mode as f32 * 0.2,
            if mode == 5 { 1. } else { mode as f32 * 0.15 },
        ];
        for (index, value) in indices.into_iter().zip(values) {
            host.set_control(node, index, value).unwrap();
        }
        world.fill_duplex(page, 2, &input, 3);
    }
    while let Some(e) = events.poll() {
        assert!(!matches!(e, plyphon::Event::SynthFailed { .. }));
    }
    out
}

#[test]
fn rings_string_synth_matches_original_chords_stops_and_six_live_effects() {
    let mut reference = include_str!("../reference/rings_organ.txt")
        .split_whitespace()
        .map(|v| v.parse::<f32>().unwrap());
    let stereo = render(48000., 64);
    for (mode, page) in stereo.chunks(7680).enumerate() {
        for tick in (96..3840).step_by(192) {
            for frame in [tick + 5, tick + 17] {
                for lane in 0..2 {
                    let expected = reference.next().unwrap();
                    let error = (page[2 * frame + lane] - expected).abs();
                    assert!(error < 0.000035,"effect {mode} frame {frame} lane {lane}, error {error}, expected {expected}");
                }
            }
        }
    }
    assert!(reference.next().is_none());
    for rate in [44100., 96000.] {
        assert_eq!(render(rate, 16), render(rate, 128));
    }
}
