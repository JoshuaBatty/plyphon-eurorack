use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn render(model: usize, drift: bool, rate: f64, block: usize) -> Vec<u32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: rate,
        block_size: block,
        input_channels: 2,
        output_channels: 1,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.braids")
        .unwrap();
    for (name, value) in [
        ("model", model as f32),
        ("input_strike", 1.),
        ("input_sync", 2.),
        ("drift", 4.),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    let indices = [
        "frequency",
        "timbre",
        "color",
        "ad_attack",
        "ad_decay",
        "ad_pitch",
        "ad_timbre",
        "ad_color",
        "ad_vca",
        "scale",
        "root",
        "signature",
        "signature_seed",
        "sample_rate",
        "resolution",
    ]
    .map(|name| def.param_index(name).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut hashes = Vec::new();
    for row in 0..if drift { 1 } else { 7 } {
        let pitch = 45. * 128. + (row * 237 + 53) as f32;
        let values = [
            440. * ((pitch / 128. - 69.) / 12.).exp2(),
            (5300 + row * 3100) as f32 / 32767.,
            (2800 + row * 4000) as f32 / 32767.,
            if row == 6 { 15. } else { (row % 3) as f32 },
            if row == 0 { 15. } else { (6 - row) as f32 },
            if !drift && row != 3 && row % 2 == 1 {
                15.
            } else {
                0.
            },
            if drift || row == 3 || row % 3 == 1 {
                0.
            } else {
                (row * 2) as f32
            },
            if !drift && row % 2 == 0 { 15. } else { 0. },
            f32::from(!drift && row != 3),
            (row * 8) as f32,
            row as f32,
            (row % 5) as f32,
            if row == 0 {
                0x21c4 as f32
            } else {
                (row * 2730) as f32
            },
            if drift { 6. } else { row as f32 },
            (6 - row) as f32,
        ];
        for (index, value) in indices.into_iter().zip(values) {
            host.set_control(node, index, value).unwrap();
        }
        let frames = if drift { 24 * 90000 } else { 3072 };
        let mut hash = 2166136261_u32;
        let mut start = 0;
        while start < frames {
            let n = (frames - start).min(3072);
            let input: Vec<_> = (start..start + n)
                .flat_map(|i| {
                    [
                        f32::from(matches!(i, 48 | 1008 | 2016)),
                        f32::from(!drift && i % 24 == 5),
                    ]
                })
                .collect();
            let mut out = vec![0.; n];
            world.fill_duplex(&mut out, 1, &input, 2);
            for a in out {
                assert!(a.is_finite());
                let sample = (a * (32768. / 0.35)).round() as i16;
                hash = (hash ^ u32::from(sample as u16)).wrapping_mul(16777619);
            }
            start += n;
        }
        hashes.push(hash);
    }
    while let Some(e) = events.poll() {
        assert!(!matches!(e, plyphon::Event::SynthFailed { .. }));
    }
    hashes
}

#[test]
fn braids_performance_and_output_follow_the_original_signal_chain() {
    let mut rows = include_str!("../reference/braids_performance.txt").lines();
    for (m, model) in [0, 1, 2, 7, 12, 8, 12].into_iter().enumerate() {
        for (row, hash) in render(model, m == 6, 96000., 64).into_iter().enumerate() {
            let expected =
                u32::from_str_radix(rows.next().unwrap().split_whitespace().last().unwrap(), 16)
                    .unwrap();
            assert_eq!(
                hash,
                expected,
                "model {model}, drift {}, settings {row}",
                m == 6
            );
        }
    }
    assert!(rows.next().is_none());
}

#[test]
fn braids_strikes_and_crushed_output_are_independent_of_host_block_size() {
    for rate in [44100., 48000.] {
        for model in [0, 4, 7, 12, 41] {
            assert_eq!(
                render(model, false, rate, 16),
                render(model, false, rate, 128)
            );
        }
    }
}

fn level_after_edit(strike: bool) -> Vec<f32> {
    let (mut host, _, mut world) = plyphon::engine(Options {
        sample_rate: 96000.,
        block_size: 64,
        input_channels: 1,
        output_channels: 1,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.braids")
        .unwrap();
    for (k, v) in [("model", 12.), ("input_strike", 1.), ("ad_decay", 12.)] {
        let i = def.param_index(k).unwrap();
        def.params[i].default = v;
    }
    let vca = def.param_index("ad_vca").unwrap();
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut gates = [0.; 768];
    gates[82] = f32::from(strike);
    let mut out = vec![0.; 768];
    world.fill_duplex(&mut out, 1, &gates, 1);
    host.set_control(node, vca, 1.).unwrap();
    world.fill_duplex(&mut out, 1, &[0.; 768], 1);
    out
}

#[test]
fn braids_enabling_the_vca_during_a_note_uses_the_running_envelope() {
    let hit = level_after_edit(true);
    let rest = level_after_edit(false);
    assert!(hit[512..].iter().any(|x| x.abs() > 0.05));
    assert!(rest[512..].iter().all(|x| *x == 0.));
}
