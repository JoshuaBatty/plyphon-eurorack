use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn patch(model: f32, block: usize) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 47872.34,
        block_size: block,
        input_channels: 4,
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
        ("lpg_mode", 1.),
        ("input_pitch", 3.),
        ("input_timbre", 4.),
        ("pitch_modulation", 1.),
        ("timbre_modulation", -0.8),
        ("morph_modulation", 0.7),
        ("frequency", 220.),
        ("harmonics", 0.3),
        ("timbre", 0.47),
        ("morph", 0.58),
        ("decay", 0.4),
        ("lpg_colour", 0.65),
    ] {
        let index = def.param_index(key).unwrap();
        def.params[index].default = value;
    }
    let pitch = def.param_index("input_pitch").unwrap();
    let timbre = def.param_index("input_timbre").unwrap();
    let morph = def.param_index("input_morph").unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut stereo = vec![0.; 6144];
    for (page, out) in stereo.chunks_mut(1536).enumerate() {
        if page == 1 {
            host.set_control(node, timbre, -1.).unwrap();
            host.set_control(node, morph, 5.).unwrap();
        } else if page == 2 {
            host.set_control(node, pitch, -1.).unwrap();
            host.set_control(node, timbre, 4.).unwrap();
        }
        let cv: Vec<_> = (page * 768..(page + 1) * 768)
            .flat_map(|i| {
                let k = i / 12;
                [
                    f32::from(i % 384 < 96),
                    ((k % 5) as f32 - 2.) * 4.,
                    ((k % 7) as f32 - 3.) * 0.25,
                    ((k % 3) as f32 - 1.) * 0.7,
                ]
            })
            .collect();
        world.fill_duplex(out, 2, &cv, 4);
    }
    while let Some(e) = events.poll() {
        assert!(!matches!(e, plyphon::Event::SynthFailed { .. }));
    }
    stereo
}

#[test]
fn plaits_three_modulation_buses_follow_the_original_voice_across_live_repatches() {
    let mut reference = include_str!("../reference/plaits_external.txt")
        .split_whitespace()
        .map(|s| s.parse::<i16>().unwrap());
    for model in [4., 23., 15.] {
        let stereo = patch(model, 64);
        assert_eq!(stereo, patch(model, 16));
        for tick in (0..256).step_by(11) {
            let frame = tick * 12 + 7;
            for lane in 0..2 {
                let expected = (1. - f32::from(reference.next().unwrap())) / 32767.;
                let error = (expected - stereo[2 * frame + lane] / 0.35).abs();
                assert!(
                    error < 1.5 / 32767.,
                    "model {model}, frame {frame}, lane {lane}, error {error}"
                );
            }
        }
    }
    assert!(reference.next().is_none());
}
