use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn render(name: &str, params: &[(&str, f32)], input: &[f32], width: usize) -> Vec<f32> {
    render_inputs(name, params, input, 1, width)
}

pub(super) fn render_inputs(
    name: &str,
    params: &[(&str, f32)],
    input: &[f32],
    channels: usize,
    width: usize,
) -> Vec<f32> {
    render_configured(name, params, input, channels, width, 48000., 64)
}

pub(super) fn render_at(
    name: &str,
    params: &[(&str, f32)],
    input: &[f32],
    width: usize,
    sample_rate: f64,
    block_size: usize,
) -> Vec<f32> {
    render_configured(name, params, input, 1, width, sample_rate, block_size)
}

pub(super) fn render_configured(
    name: &str,
    params: &[(&str, f32)],
    input: &[f32],
    channels: usize,
    width: usize,
    sample_rate: f64,
    block_size: usize,
) -> Vec<f32> {
    let (mut controller, mut nrt, mut world) = plyphon::engine(Options {
        sample_rate,
        block_size,
        input_channels: channels,
        output_channels: width,
        ..Default::default()
    });
    register(controller.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(def, _, _)| def.name == name)
        .unwrap();
    for param in &mut def.params {
        if param.name.starts_with("input_") && param.default >= 0. {
            param.default = width as f32;
        }
    }
    for &(name, value) in params {
        def.params
            .iter_mut()
            .find(|p| p.name == name)
            .unwrap()
            .default = value;
    }

    controller.add_synthdef(def);
    controller
        .synth_new(name, ROOT_GROUP_ID, AddAction::Tail)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut output = vec![0.; input.len() / channels * width];
    world.fill_duplex(&mut output, width, input, channels);
    while let Some(event) = nrt.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{name}: {event:?}"
        );
    }
    output
}

#[test]
fn every_module_processes_a_signal_in_a_plain_engine() {
    let input = (0..16384)
        .map(|i| if i % 211 < 64 { 0.4 } else { 0. })
        .collect::<Vec<_>>();
    let defs = plyphon::synthdef::read::parse(SYNTHDEFS).unwrap();
    assert_eq!(defs.len(), 27);
    for (def, _, _) in defs {
        let rendered = render(&def.name, &[], &input, 8);
        assert!(
            rendered.iter().all(|x| x.is_finite()),
            "{} is non-finite",
            def.name
        );
        assert!(
            rendered.iter().any(|x| x.abs() > 1e-5),
            "{} is silent",
            def.name
        );
    }
}

#[test]
fn bernoulli_endpoints_route_each_input_gate_exclusively() {
    let input = (0..1024)
        .map(|i| {
            if (i % 200) >= 14 && (i % 200) < 67 {
                1.
            } else {
                0.
            }
        })
        .collect::<Vec<_>>();
    let output = render(
        "eurorack.branches",
        &[("bias_a", 0.), ("bias_b", 1.)],
        &input,
        4,
    );
    for (&gate, frame) in input.iter().zip(output.as_chunks::<4>().0) {
        assert_eq!(frame, &[gate, 0., 0., gate]);
    }
}

#[test]
fn locked_random_loop_repeats_on_external_clock_edges() {
    let input = (0..4096)
        .map(|i| if i % 128 < 16 { 1. } else { 0. })
        .collect::<Vec<_>>();
    let out = render(
        "eurorack.marbles",
        &[("memory", 0.5), ("length", 4.), ("seed", 42.)],
        &input,
        6,
    );
    let cv = |step: usize| out[(step * 128 + 16) * 6 + 3];
    for i in 4..31 {
        assert_eq!(cv(i), cv(i - 4));
    }
    assert_ne!(
        cv(1),
        cv(2),
        "{:?}",
        (0..8)
            .map(|i| &out[(i * 128 + 4) * 6..][..6])
            .collect::<Vec<_>>()
    );
}

#[test]
fn topographic_map_matches_the_first_reference_cell() {
    let input = (0..8192)
        .map(|i| if i % 256 == 8 { 1. } else { 0. })
        .collect::<Vec<_>>();
    let out = render(
        "eurorack.grids",
        &[
            ("input_reset", 7.),
            ("x", 0.),
            ("y", 0.),
            ("kick", 0.5),
            ("chaos", 0.),
        ],
        &input,
        6,
    );
    let table = include_bytes!("../../src/instruments/grids/tables/drum-map.u8");
    for step in 0..32 {
        // The origin of the printed map is node 10. The AVR performs two
        // eight-bit crossfades even when both interpolation fractions are zero.
        let value = u32::from(table[10 * 96 + step]);
        let level = (((value * 255) >> 8) * 255) >> 8;
        let frame = &out[(step * 256 + 8) * 6..][..6];
        assert_eq!(frame[0], f32::from(level > 127));
        assert_eq!(frame[3], f32::from(level > 192));
    }
}

#[test]
fn step_segment_waits_for_a_second_rising_edge() {
    let input = (0..512)
        .map(|i| if i == 32 || i == 256 { 1. } else { 0. })
        .collect::<Vec<_>>();
    let out = render(
        "eurorack.stages",
        &[
            ("count", 2.),
            ("type1", 2.),
            ("level1", 0.7),
            ("time1", 0.001),
            ("type2", 1.),
            ("level2", 0.2),
        ],
        &input,
        2,
    );
    assert_eq!(out[254 * 2 + 1], 1.);
    assert!((out[254 * 2] - 0.7).abs() < 1e-5);
    assert_eq!(&out[256 * 2..][..2], &[0.2, 2.]);
}

#[test]
fn utility_outputs_preserve_channel_order_and_polarity() {
    let input = (0..1024)
        .map(|i| (i % 31) as f32 / 16. - 1.)
        .collect::<Vec<_>>();
    let links = render("eurorack.links", &[], &input, 6);
    let kinks = render("eurorack.kinks", &[], &input, 7);
    for ((&x, link), kink) in input
        .iter()
        .zip(links.as_chunks::<6>().0)
        .zip(kinks.as_chunks::<7>().0)
    {
        for (actual, expected) in link.iter().zip([x, x, x, 2. * x, 2. * x, x]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        assert_eq!(&kink[..5], &[-x, x.max(0.), x.abs(), x, x]);
    }
}

#[test]
fn midi_octaves_and_gate_edges_remain_independent() {
    let input = (0..512)
        .map(|i| if (120..184).contains(&i) { 1. } else { 0. })
        .collect::<Vec<_>>();
    let output = render(
        "eurorack.yarns",
        &[
            ("note_a", 48.),
            ("note_b", 60.),
            ("note_c", 72.),
            ("note_d", 84.),
            ("input_gate_b", 10.),
            ("input_gate_d", 10.),
        ],
        &input,
        8,
    );
    for (&gate, frame) in input.iter().zip(output.as_chunks::<8>().0).skip(64) {
        assert_eq!(frame, &[-1., gate, 0., 0., 1., gate, 2., 0.]);
    }
}

#[test]
fn beads_manual_seed_uses_the_selected_grain_envelope() {
    let mut trigger = vec![0.; 24_576];
    trigger[64] = 1.;
    let grain = |shape| {
        render(
            "eurorack.beads",
            &[
                ("source", 1.),
                ("freeze", 1.),
                ("density", 0.),
                ("reverb", 0.),
                ("mix", 1.),
                ("scatter", 0.),
                ("size", 0.20),
                ("shape", shape),
            ],
            &trigger,
            2,
        )
    };
    let square = grain(0.);
    let reverse = grain(1.);
    let energy = |signal: &[f32], from: usize, to: usize| {
        signal.as_chunks::<2>().0[from..to]
            .iter()
            .map(|p| p[0] * p[0])
            .sum::<f32>()
    };
    assert!(energy(&square, 600, 1400) > 100.);
    assert!(energy(&reverse, 600, 1400) < 0.05 * energy(&square, 600, 1400));
    assert!(energy(&reverse, 8000, 9000) > 10. * energy(&reverse, 600, 1400));
    assert!(energy(&square, 11_000, 24_000) < 1e-7);
    assert!(energy(&reverse, 11_000, 24_000) < 1e-7);
}
