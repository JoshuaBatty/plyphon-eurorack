use super::collection::render_at;

fn sync(i: usize) -> f32 {
    let edge = match (i / 24) % 4 {
        0 => matches!(i % 24, 4 | 9 | 14 | 23),
        1 => matches!(i % 24, 1 | 8 | 21),
        2 => i % 24 == 22,
        _ => false,
    };
    f32::from(edge)
}

#[test]
fn digital_oscillators_match_native_samples_through_control_and_sync_changes() {
    // Each row is the six consecutive 3072-sample buffers from braids_digital.cc.
    for (model, hashes) in [
        (
            7,
            [
                0x0820d12b, 0x9cebcdf3, 0xea5eda6b, 0xa2c75cb0, 0x34875b6f, 0x8598ba51,
            ],
        ),
        (
            8,
            [
                0x30f67ef8, 0xe34e6a43, 0xcbb573a0, 0x02f88745, 0x65c8a61f, 0xe12fdb77,
            ],
        ),
        (
            9,
            [
                0xc0c03309, 0x3bcac19a, 0x33c16380, 0xd60f38d2, 0xa4a55aa6, 0x3644c262,
            ],
        ),
        (
            10,
            [
                0xcf108db0, 0x1e4feed3, 0xbbe6eb02, 0x7324a273, 0xbb3652b8, 0xba4c7ab8,
            ],
        ),
        (
            11,
            [
                0xaa6578bf, 0x1c592ff1, 0x911fa1bc, 0x85503cdf, 0x9d68f531, 0xdd28654a,
            ],
        ),
    ] {
        check_digital(model, hashes);
    }
}

fn check_digital(selection: u32, hashes: [u32; 6]) {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 96000.,
        block_size: 16,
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
    let model = def.param_index("model").unwrap();
    def.params[model].default = selection as f32;
    let input = def.param_index("input_sync").unwrap();
    def.params[input].default = 1.;
    let controls = ["frequency", "timbre", "color"].map(|name| def.param_index(name).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let gates: Vec<_> = (0..3072).map(sync).collect();
    for ((pitch, timbre, color), reference) in [
        (45 * 128 + 7, 0, 0),
        (69 * 128, 25971, 16384),
        (105 * 128 + 1, 31247, 32767),
        (116 * 128 + 13, 17, 8500),
        (92 * 128 + 59, 10649, 24003),
        (58 * 128, 32767, 32767),
    ]
    .into_iter()
    .zip(hashes)
    {
        let hz = 440. * ((pitch as f32 / 128. - 69.) / 12.).exp2();
        let values = [hz, timbre as f32 / 32767., color as f32 / 32767.];
        for (index, value) in controls.into_iter().zip(values) {
            host.set_control(node, index, value).unwrap();
        }
        let mut out = [0.; 3072];
        world.fill_duplex(&mut out, 1, &gates, 1);
        let hash = out.iter().fold(2166136261u32, |hash, x| {
            let word = (x * (32768. / 0.35)).round() as i16 as u16;
            (hash ^ u32::from(word)).wrapping_mul(16777619)
        });
        assert_eq!(hash, reference, "model {selection}, pitch {pitch}");
    }
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
}

#[test]
fn native_braids_oscillators_hold_the_same_samples_at_host_rates() {
    for model in 7..=11 {
        let params = [
            ("model", model as f32),
            ("frequency", 880.),
            ("timbre", 0.62),
            ("color", 0.27),
        ];
        for rate in [44100, 48000, 88200, 192000] {
            let mut gates = [0.; 3072];
            let mut native_gates = [0.; 8192];
            for frame in [105usize, 282, 373, 1066, 1589] {
                gates[frame] = 1.;
                native_gates[(frame * 96000).div_ceil(rate)] = 1.;
            }
            let native = render_at("eurorack.braids", &params, &native_gates, 1, 96000., 64);
            let render =
                |block| render_at("eurorack.braids", &params, &gates, 1, rate as f64, block);
            let out = render(16);
            assert_eq!(out, render(128));
            for (i, &sample) in out.iter().enumerate() {
                // Integrate the known 96 kHz samples over this host sample.
                let mut t = i * 96000;
                let end = t + 96000;
                let mut sum = 0.;
                while t < end {
                    let index = t / rate;
                    let next = ((index + 1) * rate).min(end);
                    sum += f64::from(native[index]) * (next - t) as f64;
                    t = next;
                }
                assert!(
                    (f64::from(sample) - sum / 96000.).abs() < 0.0000001,
                    "{rate} Hz frame {i}"
                );
            }
        }
    }
    let silent = render_at(
        "eurorack.braids",
        &[("model", 7.), ("frequency", 16000.)],
        &[0.; 512],
        1,
        96000.,
        64,
    );
    assert!(silent.iter().all(|&x| x == 0.));
}

#[test]
fn an_odd_sync_split_by_the_host_resets_the_second_sample() {
    let params = [("model", 7.), ("frequency", 440.)];
    let mut gates = [0.; 512];
    gates[193] = 1.;
    let render =
        |gates: &[f32], block| render_at("eurorack.braids", &params, gates, 1, 96000., block);
    let whole = render(&gates, 16);
    let split = render(&gates, 1);
    let dry = render(&[0.; 512], 1);
    assert_eq!(split[..193], dry[..193]);
    assert_ne!(split[192], whole[192]);
    assert_eq!(split[193..], whole[193..]);
}
