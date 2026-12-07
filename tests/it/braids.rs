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

#[test]
fn analog_models_match_the_native_macro_oscillator() {
    // Each row hashes six consecutive control settings from braids_analog.cc.
    let fixtures = [
        [
            0xc8412f97, 0x7d6535ce, 0x0813ff3e, 0x361192bf, 0x63ebf4ed, 0x53b26a66,
        ],
        [
            0xb1130484, 0x3592d9c5, 0xe450a9cd, 0xd8c9d761, 0xf3b1a478, 0x27187ab8,
        ],
        [
            0x301e1808, 0x6949a452, 0x6943584f, 0xa0b29429, 0xd18351e7, 0x6123dbdc,
        ],
        [
            0xc207aa51, 0xf9fc0d6d, 0xb5dd9039, 0x32540431, 0x6c041160, 0xda9f7763,
        ],
        [
            0x6b55617d, 0x883fb8ba, 0x955fbe49, 0x62f1b56e, 0x54bcdc40, 0x3b9027f6,
        ],
        [
            0x2d020dc5, 0x738f799a, 0xbcf56e84, 0xdeeba776, 0x45d8c41c, 0xcf3646c3,
        ],
        [
            0xee5b47aa, 0x3508a06b, 0xa8bc6752, 0x7fa7df62, 0xe8e53222, 0xbba4d62c,
        ],
        [
            0xbdd28dc5, 0x917409c8, 0x190db940, 0xb949cb5c, 0x5794bd6d, 0x84bb0b30,
        ],
        [
            0x0cbc92a3, 0x88fc2ade, 0xd5f684b3, 0x99d49b7b, 0xff6a2b9e, 0x5753da2e,
        ],
        [
            0x28bf1616, 0x5a27438e, 0xa500007a, 0x4579f0e3, 0x81d019a0, 0xd06b9940,
        ],
        [
            0x94f80dc5, 0x94f80dc5, 0x62759e52, 0xdbff3e62, 0x1c33a769, 0x0232a17f,
        ],
        [
            0x127f87bd, 0x0f543d39, 0x786a3d2e, 0xa1d255ce, 0xcabf27ad, 0xb70dca27,
        ],
        [
            0x76acab9b, 0x11251c0b, 0xe2bcff09, 0xcb303021, 0x782e6445, 0xbbe4dfa1,
        ],
    ];
    for (model, hashes) in fixtures.into_iter().enumerate() {
        check_digital(model as u32 + 12, hashes);
    }
}

#[test]
fn formant_models_match_the_native_macro_oscillator() {
    for (index, hashes) in [
        (
            25,
            [
                0xac369281, 0x55c39b98, 0xba929e72, 0xa9dd6000, 0x88364727, 0x988a0dad,
            ],
        ),
        (
            26,
            [
                0xd2342167, 0x7eac36a7, 0xe0b57e85, 0x65c2cd5a, 0xaef2f094, 0x0552b1ef,
            ],
        ),
        (
            27,
            [
                0x0cbcf540, 0x70b1e53e, 0xb1aa9fcb, 0x92df0b6a, 0xc3cae269, 0xf2cc2e71,
            ],
        ),
    ] {
        check_digital(index, hashes);
    }
}

#[test]
fn swarm_and_comb_match_the_native_macro_oscillator() {
    for (index, hashes) in [
        (
            28,
            [
                0x9f1f4d41, 0xdebb71ab, 0x1f331297, 0x79fddb53, 0x473ca218, 0x6c10a338,
            ],
        ),
        (
            29,
            [
                0x819cd5ed, 0x7c5d3081, 0x09e6d370, 0x05277e7a, 0xadc0afab, 0x528c184b,
            ],
        ),
    ] {
        check_digital(index, hashes);
    }
}

#[test]
fn wavetable_line_and_chords_match_the_native_macro_oscillator() {
    for (index, hashes) in [
        (
            30,
            [
                0xa83d95c5, 0x6ee9e344, 0xb5ab7870, 0xd3c25df0, 0x11974da0, 0x6fbce092,
            ],
        ),
        (
            31,
            [
                0xb7afcf10, 0x7a3efa29, 0x54236419, 0x3e93ca22, 0xa20721d8, 0x5c1a1458,
            ],
        ),
    ] {
        check_digital(index, hashes);
    }
}

#[test]
fn wave_line_holds_the_last_wave_at_the_end_of_the_scan() {
    let render = |timbre| {
        render_at(
            "eurorack.braids",
            &[("model", 30.), ("timbre", timbre), ("color", 1.)],
            &[0.; 2048],
            1,
            96000.,
            64,
        )
    };
    let full = render(1.);
    let near = render(0.999);
    assert_eq!(full[1024..], near[1024..]);
    assert!(full[1024..].iter().any(|x| x.abs() > 0.01));
}

#[test]
fn noise_models_match_the_native_macro_oscillator() {
    for (index, hashes) in [
        (
            32,
            [
                0x147f607b, 0xce77fa53, 0x460d39f9, 0x90ee6756, 0x9b002d2d, 0x2d85320e,
            ],
        ),
        (
            33,
            [
                0x120063fd, 0xe006f307, 0x2fb4c5f9, 0x10e97d4d, 0xa632187f, 0x005dbabd,
            ],
        ),
        (
            34,
            [
                0xcc0e0dc5, 0x6e8004f8, 0x5b066dc5, 0xf68f3f0e, 0x5efdecbe, 0x6fd71af9,
            ],
        ),
        (
            35,
            [
                0x5592dc02, 0x531447d4, 0x4bb6aac3, 0xe2684dc5, 0xbf331ad7, 0x1f7c1451,
            ],
        ),
        (
            36,
            [
                0x99fb0dc5, 0xcf6b2dbb, 0xc4e6ccbb, 0xc813b041, 0x44b99d87, 0xe4f0085f,
            ],
        ),
    ] {
        check_digital(index, hashes);
    }
}

#[test]
fn radio_models_match_the_native_macro_oscillator() {
    for (index, hashes) in [
        (
            37,
            [
                0x8bd445c2, 0x0eda606b, 0x3b1a62d2, 0x74f37c24, 0xd7fd3a22, 0xc833237b,
            ],
        ),
        (
            38,
            [
                0xee717e08, 0x85d2c8f0, 0x2300747c, 0x28983435, 0x81f47cf5, 0xf218fd8d,
            ],
        ),
    ] {
        check_digital(index, hashes);
    }
}

#[test]
fn plucked_bowed_reed_and_flute_match_reference_with_repeated_strikes() {
    // Original digital dispatch slots 15..=18 (macro selectors 28..=31).
    for (index, hashes) in [
        [
            0x3735e83c, 0xcaebc4e4, 0xcededc54, 0x36397f7c, 0xdb52d25c, 0xda5b9431,
        ],
        [
            0x5a51d4a1, 0x83a74b9a, 0xa641a210, 0xced45765, 0x159f39cf, 0x38cfd197,
        ],
        [
            0x2ce43b39, 0x6bb6e290, 0x8b9928e9, 0x941bba97, 0xd2f095a2, 0xf088f945,
        ],
        [
            0x99fb0dc5, 0x85bc4cc5, 0xc46ea4c5, 0x0e9e1ec5, 0xc5056cc5, 0x2bf311c5,
        ],
    ]
    .into_iter()
    .enumerate()
    {
        check_digital(44 + index as u32, hashes);
    }
}

#[test]
fn switching_string_and_comb_models_starts_with_a_clean_delay() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let render = |first, second| {
        let (mut host, _, mut world) = plyphon::engine(Options {
            sample_rate: 96000.,
            block_size: 32,
            output_channels: 1,
            ..Default::default()
        });
        register(host.registry_mut());
        let mut def = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.braids")
            .unwrap()
            .0;
        let model = def.param_index("model").unwrap();
        def.params[model].default = first;
        let sync = def.param_index("input_sync").unwrap();
        def.params[sync].default = 30.;
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut out = vec![0.; 4096];
        world.fill_duplex(&mut out, 1, &[], 0);
        host.set_control(node, model, second).unwrap();
        world.fill_duplex(&mut out, 1, &[], 0);
        out
    };
    for (first, second) in [(29., 44.), (44., 29.), (45., 47.)] {
        let after = render(first, second);
        assert_eq!(after, render(0., second));
        assert!(after.iter().any(|sample| sample.abs() > 1e-4));
    }
}

#[test]
fn waveguides_remain_bounded_at_the_frequency_limits() {
    for model in 44..=47 {
        for (frequency, timbre, color) in [(8., 0., 1.), (16000., 1., 0.)] {
            let params = [
                ("model", model as f32),
                ("frequency", frequency),
                ("timbre", timbre),
                ("color", color),
            ];
            let out = render_at("eurorack.braids", &params, &[0.; 4096], 1, 96000., 32);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 0.35));
        }
    }
}

fn check_digital(selection: u32, hashes: [u32; 6]) {
    check_reference(selection, hashes, false);
}
pub(super) fn check_reference(selection: u32, hashes: [u32; 6], retrigger: bool) {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let waveguide = (44..=47).contains(&selection);
    let channels = if retrigger || waveguide { 2 } else { 1 };
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: 96000.,
        block_size: 16,
        input_channels: channels,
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
    if retrigger || waveguide {
        let index = def.param_index("input_strike").unwrap();
        def.params[index].default = 2.;
    }
    let controls = ["frequency", "timbre", "color"].map(|name| def.param_index(name).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.braids", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let frames = if selection == 38 { 96000 } else { 3072 };
    let mut gates = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        gates.push(sync(i));
        if waveguide {
            gates.push(f32::from(matches!(i, 33 | 858 | 1776 | 2371)));
        } else if retrigger {
            gates.push(f32::from(i == 17 * 24 || i == 82 * 24));
        }
    }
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
        // The original wave-line table has no guard at its upper endpoint.
        let timbre = if selection == 30 && timbre == 32767 {
            32000
        } else {
            timbre
        };
        let values = [hz, timbre as f32 / 32767., color as f32 / 32767.];
        for (index, value) in controls.into_iter().zip(values) {
            host.set_control(node, index, value).unwrap();
        }
        let mut out = vec![0.; frames];
        world.fill_duplex(&mut out, 1, &gates, channels);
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
    for model in 7..=47 {
        let params = [
            ("model", model as f32),
            ("input_strike", if model >= 39 { 1. } else { -1. }),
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
