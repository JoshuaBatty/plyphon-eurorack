use plyphon::{synthdef::InputRef, AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

const PROBES: [usize; 40] = [
    127, 128, 129, 130, 134, 141, 160, 190, 191, 192, 193, 196, 210, 252, 254, 255, 256, 257, 260,
    271, 310, 383, 384, 400, 431, 432, 433, 464, 495, 496, 510, 511, 512, 557, 558, 559, 560, 561,
    562, 600,
];

fn render(
    patch: &[f32],
    level: f32,
    rate: u32,
    block: usize,
    gate: &[f32],
    fixed_damping: Option<(f32, f32)>,
) -> Vec<[f32; 4]> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: f64::from(rate),
        block_size: block,
        input_channels: 1,
        output_channels: 4,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.elements")
        .unwrap();
    for (name, value) in [
        ("input_gate", 4.),
        ("input_external", 5.),
        ("bow", 0.),
        ("blow", 0.),
        ("strike_model", patch[0]),
        ("strike_shape", patch[1]),
        ("strike_timbre", patch[2]),
        ("strike_signature", patch[3]),
        ("strike", level),
        ("space", 0.),
    ] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    if let Some((damping, mute)) = fixed_damping {
        let body = def
            .units
            .iter_mut()
            .find(|u| u.name == "EurorackResonator")
            .unwrap();
        body.inputs[5] = InputRef::Constant(damping);
        body.inputs[7] = InputRef::Constant(mute);
    }
    // Monitor drive and contact on two extra buses alongside the public stereo output.
    let strike = def
        .units
        .iter()
        .position(|u| u.name == "EurorackElementsStrike")
        .unwrap() as u32;
    let sink = def.units.iter_mut().find(|u| u.name == "Out").unwrap();
    for output in 0..2 {
        sink.inputs.push(InputRef::Unit {
            unit: strike,
            output,
        });
    }
    host.add_synthdef(def);
    host.synth_new("eurorack.elements", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut out = vec![0.; gate.len() * 4];
    world.fill_duplex(&mut out, 4, gate, 1);
    while let Some(event) = events.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{event:?}"
        );
    }
    out.as_chunks::<4>().0.to_vec()
}

#[test]
fn two_strikes_match_the_original_excitation_and_contact_on_repeated_gates() {
    let gate: Vec<_> = (0..640)
        .map(|i| {
            f32::from((128..192).contains(&i) || (384..400).contains(&i) || (432..480).contains(&i))
        })
        .collect();
    for row in include_str!("../reference/elements_strike.txt").lines() {
        let values: Vec<f32> = row.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let reference = values[4..].as_chunks::<2>().0;
        assert_eq!(reference.len(), PROBES.len());
        let full = render(&values[..4], 1., 32000, 16, &gate, None);
        let body = render(&values[..4], 0.8, 32000, 16, &gate, None);
        assert!(body.iter().any(|f| f[0].abs() > 1e-3));
        for (i, &[hit, mute]) in PROBES.into_iter().zip(reference) {
            for observed in [
                (full[i][0] - body[i][0]) * 2.,
                (full[i][1] - body[i][1]) * 2.,
                full[i][2] / 0.75,
            ] {
                assert!(
                    (observed - hit).abs() < 0.00003,
                    "patch {:?}, frame {i}: {observed} vs {hit}",
                    &values[..4]
                );
            }
            assert!((full[i][3] / 0.1875 - mute).abs() < 0.000003, "mute at {i}");
        }
        let split = render(&values[..4], 1., 32000, 128, &gate, None);
        assert_eq!(full, split);
    }
}

#[test]
fn a_one_sample_gate_releases_the_pick_after_its_physical_delay() {
    for rate in [32000, 44100, 48000, 96000] {
        let start = 63;
        let release = start + (127. * f64::from(rate) / 32000.).round() as usize;
        let mut input = vec![0.; 1024];
        input[start] = 1.;
        let out = render(&[2., 0.125, 0.7, 0.], 1., rate, 64, &input, None);
        assert!(out[start][2] < 0.);
        assert!(out[start..release].iter().all(|f| f[2] <= 0.));
        assert!(out[release][2] > 0.);
    }
}

#[test]
fn constant_contact_reduces_the_modal_decay_by_its_full_amount() {
    let mut gate = vec![0.; 1024];
    gate[128] = 1.;
    let with = |base, mute| {
        render(
            &[1., 0., 0.5, 0.],
            0.8,
            32000,
            64,
            &gate,
            Some((base, mute)),
        )
    };
    assert_eq!(with(0.75, 0.5), with(0.25, 0.));
    assert_ne!(with(0.75, 0.5), with(0.75, 0.));
}

#[test]
fn releasing_the_mallet_damps_the_body_without_changing_the_attack() {
    let mut gate = vec![0.; 8192];
    gate[128..192].fill(1.);
    let hit = |shape| render(&[1., shape, 0.75, 0.], 0.8, 32000, 64, &gate, None);
    let muted = hit(0.);
    let open = hit(1.);
    for i in 128..192 {
        assert_eq!(&muted[i][..2], &open[i][..2]);
    }
    let energy = |tail: &[[f32; 4]]| tail.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
    assert!(energy(&muted[2048..]) < energy(&open[2048..]));
}

fn particle_trace(shape: f32) -> Vec<[f32; 6]> {
    include_str!("../reference/elements_particles.txt")
        .lines()
        .map(|row| {
            let mut columns = row.split_whitespace().map(|word| word.parse().unwrap());
            std::array::from_fn(|_| columns.next().unwrap())
        })
        .filter(|row| row[0] == shape)
        .collect()
}

fn host_frame(native: usize, rate: u32) -> usize {
    (native as u64 * u64::from(rate)).div_ceil(32000) as usize
}

fn particle_gate(rate: u32) -> Vec<f32> {
    let first = host_frame(128, rate)..host_frame(88064, rate);
    let second = host_frame(96000, rate)..host_frame(112640, rate);
    (0..host_frame(122880, rate))
        .map(|i| f32::from(first.contains(&i) || second.contains(&i)))
        .collect()
}

#[test]
fn particle_bursts_match_original_filtered_impacts_and_drive_the_modal_body() {
    let gate = particle_gate(32000);
    for shape in [0.65, 1.] {
        let patch = [3., shape, 0.625, 0.];
        let out = render(&patch, 0.8, 32000, 16, &gate, None);
        assert_eq!(out, render(&patch, 0.8, 32000, 128, &gate, None));
        assert!(out.iter().any(|frame| (frame[0] - frame[1]).abs() > 0.001));
        assert!(out.iter().all(|frame| frame[3] == 0.));
        for [_, index, _, onset, early, tail] in particle_trace(shape) {
            for (offset, expected) in [(0, onset), (3, early), (11, tail)] {
                let actual = out[index as usize + offset][2] / 0.75;
                assert!(
                    (actual - expected).abs() < 0.00002 * expected.max(0.001),
                    "shape {shape}, frame {index} + {offset}: {actual} vs {expected}"
                );
            }
        }
    }
}

#[test]
fn particle_impact_times_and_relative_strength_follow_the_native_clock() {
    let trace = particle_trace(0.65);
    for (rate, block) in [(32000, 32), (44100, 64), (48000, 16), (96000, 128)] {
        let out = render(
            &[3., 0.65, 0.625, 0.],
            0.8,
            rate,
            block,
            &particle_gate(rate),
            None,
        );
        let onsets: Vec<_> = out
            .windows(2)
            .enumerate()
            .filter_map(|(i, w)| (w[0][2] < 0.00001 && w[1][2] >= 0.00001).then_some(i + 1))
            .collect();
        assert_eq!(
            onsets.len(),
            trace.len(),
            "unexpected impact count at {rate}"
        );
        let gain = out[onsets[0]][2] / trace[0][2];
        for (&onset, &[_, index, impulse, ..]) in onsets.iter().zip(&trace) {
            let start = if index < 96000. { 128 } else { 96000 };
            assert_eq!(
                onset,
                host_frame(start, rate) + host_frame(index as usize - start, rate)
            );
            assert!((out[onset][2] - impulse * gain).abs() < 0.00001);
        }
    }
}
