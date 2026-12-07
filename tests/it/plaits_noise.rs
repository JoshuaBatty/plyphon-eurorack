use super::collection::render_at;
use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

const RATE: f64 = 47_872.34;

#[test]
fn filtered_noise_matches_both_original_outputs_through_retuning_and_retrigger() {
    let mut reference = include_bytes!("../reference/plaits_noise.i16le")
        .as_chunks::<2>()
        .0
        .iter();
    for gate in [false, true] {
        let (mut host, mut events, mut world) = plyphon::engine(Options {
            sample_rate: RATE,
            block_size: 16,
            input_channels: 1,
            output_channels: 2,
            ..Default::default()
        });
        register(host.registry_mut());
        let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
            .unwrap()
            .into_iter()
            .find(|(d, _, _)| d.name == "eurorack.plaits")
            .unwrap();
        for (name, value) in [
            ("model", 3.),
            ("lpg_mode", f32::from(gate)),
            ("input_lpg", 2.),
            ("decay", 0.25),
            ("lpg_colour", 0.3),
        ] {
            let i = def.param_index(name).unwrap();
            def.params[i].default = value;
        }
        let controls =
            ["frequency", "harmonics", "timbre", "morph"].map(|n| def.param_index(n).unwrap());
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let mut input = [0.; 384];
        input[24..60].fill(1.);
        input[240] = 1.;
        for settings in [
            [220., 0., 0.4, 0.3],
            [880., 0.5, 1., 0.65],
            [440., 0.9, 0.7, 0.43],
        ] {
            for (i, value) in controls.into_iter().zip(settings) {
                host.set_control(node, i, value).unwrap();
            }
            let mut out = [0.; 768];
            world.fill_duplex(&mut out, 2, &input, 1);
            for (sample, value) in out.into_iter().enumerate() {
                // Undo graph gain and convert to the original inverted, signed DAC scale.
                let actual = (1 + (value * (-32767. / 0.35)) as i32).clamp(-32768, 32767);
                let expected = i32::from(i16::from_le_bytes(*reference.next().unwrap()));
                assert!(
                    (actual - expected).abs() <= 1,
                    "{settings:?}, gate {gate}, sample {sample}: {actual} vs {expected}"
                );
            }
        }
        while let Some(event) = events.poll() {
            assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
        }
    }
    assert!(reference.next().is_none());
}

#[test]
fn noise_clock_and_level_cv_follow_host_rates_independently_of_block_size() {
    let render = |mode, rate, block| {
        let params = [
            ("model", 3.),
            ("lpg_mode", mode),
            ("input_lpg", 2.),
            ("lpg_colour", 1.),
            ("timbre", 0.98),
        ];
        render_at("eurorack.plaits", &params, &[0.5; 2048], 2, rate, block)
    };
    let native = render(0., RATE, 64);
    for rate in [44100., 48000., 96000.] {
        let dry = render(0., rate, 16);
        assert_eq!(dry, render(0., rate, 128));
        // One host frame spans 4,787,234 units. A native frame spans host Hz * 100.
        let width = (rate * 100.) as u64;
        for (frame, stereo) in dry[..2048].as_chunks::<2>().0.iter().enumerate() {
            let mut t = frame as u64 * 4_787_234;
            let end = t + 4_787_234;
            let mut sum = [0.; 2];
            while t < end {
                let i = t / width;
                let next = ((i + 1) * width).min(end);
                for (lane, s) in sum.iter_mut().enumerate() {
                    *s += (next - t) as f64 * f64::from(native[2 * i as usize + lane]);
                }
                t = next;
            }
            for (s, output) in sum.into_iter().zip(stereo) {
                assert!((f64::from(*output) - s / 4_787_234.).abs() < 1e-7);
            }
        }
        let cv = render(2., rate, 64);
        for (&raw, value) in dry[1024..].iter().zip(&cv[1024..]) {
            assert!((value - raw * (0.65 / 0.8)).abs() < 0.00001);
        }
    }
}
