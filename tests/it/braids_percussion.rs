use super::braids::check_reference;

#[test]
fn struck_bell_and_drum_match_partial_tuning_decay_and_repeated_strikes() {
    // MacroOscillator shapes 32 and 33, with strikes on blocks 17 and 82.
    check_reference(
        39,
        [
            0x132cf6cc, 0xf9890dae, 0x78e782b4, 0x44d5c855, 0xee9aa603, 0x58ba5ca2,
        ],
        true,
    );
    check_reference(
        40,
        [
            0xdc299038, 0x661a714b, 0xac9f8381, 0xebd72358, 0xdba9e254, 0x2bc4eeae,
        ],
        true,
    );
}

#[test]
fn kick_cymbal_and_snare_match_original_macro_oscillators() {
    check_reference(
        41,
        [
            0x3797c5c5, 0x26fb83d8, 0xc86d5562, 0x8b83c938, 0xb4e5a6ad, 0x1b50ed96,
        ],
        true,
    );
    check_reference(
        42,
        [
            0xe30d970b, 0xff476e31, 0xf5e873c0, 0xd442d870, 0xed798564, 0x50b579cd,
        ],
        true,
    );
    check_reference(
        43,
        [
            0x9bcda41f, 0x2bc89565, 0x3c8df7c3, 0x4cf3c201, 0x37a6a229, 0x06a26c7d,
        ],
        true,
    );
}

#[test]
fn noisy_percussion_has_independent_state_in_each_voice() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    for model in [40, 42, 43] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: 48000.0,
            block_size: 32,
            input_channels: 1,
            output_channels: 2,
            ..Default::default()
        });
        register(host.registry_mut());
        let mut def = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.braids")
            .unwrap()
            .0;
        for (name, value) in [
            ("model", model as f32),
            ("input_sync", 2.),
            ("input_strike", 2.),
            ("color", 0.71),
            ("timbre", 0.83),
        ] {
            let index = def.param_index(name).unwrap();
            def.params[index].default = value;
        }
        let bus = def.param_index("out").unwrap();
        host.add_synthdef(def);
        for output in 0..2 {
            let node = host
                .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
                .unwrap();
            host.set_control(node, bus, output as f32).unwrap();
        }
        let gates: Vec<_> = (0..4096).map(|i| f32::from(i % 337 == 113)).collect();
        let mut output = vec![0.; 8192];
        world.fill_duplex(&mut output, 2, &gates, 1);
        assert!(output.iter().any(|v| v.abs() > 0.002));
        assert!(output.as_chunks::<2>().0.iter().all(|[a, b]| a == b));
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
    }
}
