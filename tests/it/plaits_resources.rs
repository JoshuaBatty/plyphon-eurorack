use plyphon::{AddAction, Buffer, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn data(model: u32) -> Vec<f32> {
    let mut data = vec![0u8; 4096];
    match model {
        4 => {
            data[..64].fill(192);
            for (i, sample) in data[64..64 + 264]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .enumerate()
            {
                let x = (i % 128) as i16 - 64;
                sample.copy_from_slice(&(x * x * 6).to_le_bytes());
            }
        }
        18 => {
            let bank = include_bytes!("../../src/instruments/plaits/tables/fm-banks.syx");
            let patch = &bank[4096 + 17 * 128..][..128];
            for sample in data.as_chunks_mut::<128>().0 {
                sample.copy_from_slice(patch);
            }
        }
        21 => {
            for (i, b) in data.iter_mut().enumerate() {
                *b = (((i / 64) ^ (i % 64)) * 4).wrapping_sub(126) as u8;
            }
        }
        _ => unreachable!(),
    }
    data.into_iter().map(f32::from).collect()
}

// The two stereo voices run in one world with separate output buses.
fn pair(model: u32, first: Option<Buffer>, revise: bool) -> (Vec<f32>, Vec<f32>) {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 47872.34,
        block_size: 64,
        output_channels: 4,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.plaits")
        .unwrap();
    for (k, v) in [
        ("model", model as f32),
        ("frequency", 220.),
        ("harmonics", if model == 4 { 0.5 } else { 1. }),
        ("timbre", 0.8),
        ("morph", 0.72),
    ] {
        let i = def.param_index(k).unwrap();
        def.params[i].default = v;
    }
    let out = def.param_index("out").unwrap();
    let resource = def.param_index("resource_buffer").unwrap();
    let rev = def.param_index("resource_revision").unwrap();
    host.add_synthdef(def);
    if let Some(buf) = first {
        host.buffer_set(0, Box::new(buf)).unwrap();
    }
    let a = host
        .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let b = host
        .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    host.set_control(a, resource, 0.).unwrap();
    host.set_control(b, out, 2.).unwrap();
    if revise {
        host.set_control(b, resource, 0.).unwrap();
    }
    let mut output = vec![0.; 6144 * 4];
    if revise {
        world.fill_duplex(&mut output, 4, &[], 0);
        host.buffer_fill(0, 0, 4096, 0.).unwrap();
        // Only the first voice requests new sound data.
        host.set_control(a, rev, 1.).unwrap();
    }
    world.fill_duplex(&mut output, 4, &[], 0);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
    let left = output
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|x| [x[0], x[1]])
        .collect();
    let right = output
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|x| [x[2], x[3]])
        .collect();
    (left, right)
}

#[test]
fn loaded_maps_patches_and_terrain_match_the_native_engines() {
    for (model, reference, gain) in [
        (4, include_str!("../reference/plaits_resource4.txt"), 0.6),
        (18, include_str!("../reference/plaits_resource18.txt"), 1.),
        (21, include_str!("../reference/plaits_resource21.txt"), 0.7),
    ] {
        let buf = Buffer::from_interleaved(data(model), 1, 48000.);
        let (custom, factory) = pair(model, Some(buf), false);
        let mut reference = reference
            .split_whitespace()
            .map(|s| s.parse::<f32>().unwrap());
        for frame in (8..6144).step_by(384) {
            for lane in 0..2 {
                let expected = (reference.next().unwrap() * gain).clamp(-1., 1.) * 0.35;
                assert!(
                    (custom[2 * frame + lane] - expected).abs() < 0.00002,
                    "model {model} frame {frame}, lane {lane}"
                );
            }
        }
        assert!(reference.next().is_none());
        assert!(custom
            .iter()
            .zip(&factory)
            .any(|(a, b)| (a - b).abs() > 0.05));
        let (missing, dry) = pair(model, None, false);
        assert_eq!(factory, dry);
        assert_eq!(missing, dry);
    }
}

#[test]
fn invalid_resources_fall_back_and_data_reload_is_per_instance() {
    let valid = || Buffer::from_interleaved(data(21), 1, 48000.);
    let (updated, kept) = pair(21, Some(valid()), true);
    // With the terrain knob at maximum, a flat map has almost zero main signal.
    assert!(updated
        .as_chunks::<2>()
        .0
        .iter()
        .skip(100)
        .all(|s| s[0].abs() < 0.0001));
    assert!(kept.as_chunks::<2>().0.iter().any(|s| s[0].abs() > 0.05));
    for (model, b) in [
        (4, Buffer::from_interleaved(vec![207.; 4096], 1, 48000.)),
        (18, Buffer::from_interleaved(vec![0.; 4000], 1, 48000.)),
        (21, Buffer::from_interleaved(vec![0.; 8192], 2, 48000.)),
        (
            21,
            Buffer::from_interleaved(vec![f32::NAN; 4096], 1, 48000.),
        ),
        (18, Buffer::from_interleaved(vec![10.5; 4096], 1, 48000.)),
    ] {
        let (bad, factory) = pair(model, Some(b), false);
        assert_eq!(bad, factory);
    }
}
