use plyphon::{AddAction, Controller, Options, SynthDef, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

fn start(controller: &mut Controller, def: SynthDef, controls: &[(&str, f32)]) {
    let indices: Vec<_> = controls
        .iter()
        .map(|(name, value)| {
            (
                def.params.iter().position(|p| p.name == *name).unwrap(),
                *value,
            )
        })
        .collect();
    let name = def.name.clone();
    controller.add_synthdef(def);
    let node = controller
        .synth_new(&name, ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    for (index, value) in indices {
        controller.set_control(node, index, value).unwrap();
    }
}

fn render(rate: f64, gain: f32) -> Vec<f32> {
    let (mut controller, mut nrt, mut world) = plyphon::engine(Options {
        sample_rate: rate,
        output_channels: 3,
        input_channels: 1,
        ..Default::default()
    });
    register(controller.registry_mut());
    let mut defs = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .map(|(def, _, _)| def)
        .collect::<Vec<_>>();
    let mut take = |name| defs.remove(defs.iter().position(|def| def.name == name).unwrap());
    start(
        &mut controller,
        take("eurorack.rings"),
        &[
            ("input_excitation", 3.),
            ("input_strum", 8.),
            ("out", 4.),
            ("frequency", 220.),
            ("structure", 0.28),
            ("brightness", 0.6),
            ("damping", 0.4),
        ],
    );
    start(
        &mut controller,
        take("eurorack.shades"),
        &[
            ("input_a", 4.),
            ("input_b", 8.),
            ("input_c", 8.),
            ("out", 0.),
            ("gain_a", gain),
        ],
    );
    let frames = rate as usize / 64 * 64;
    let mut input = vec![0.; frames];
    input[64] = 0.5;
    let mut output = vec![0.; frames * 3];
    world.fill_duplex(&mut output, 3, &input, 1);
    while let Some(event) = nrt.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{event:?}"
        );
    }
    output
        .as_chunks::<3>()
        .0
        .iter()
        .map(|frame| frame[0])
        .collect()
}

#[test]
fn impulse_through_resonator_and_attenuverter() {
    for rate in [44_100., 48_000., 96_000.] {
        let normal = render(rate, 1.);
        let inverted = render(rate, -1.);
        let muted = render(rate, 0.);
        assert!(normal[..64].iter().all(|x| *x == 0.));
        assert!(normal[64..128].iter().any(|x| x.abs() > 1e-6));
        assert!(normal
            .iter()
            .zip(&inverted)
            .all(|(a, b)| (a + b).abs() < 1e-6));
        assert!(muted.iter().all(|x| *x == 0.));
        let energy = |s: &[f32]| s.iter().map(|v| v * v).sum::<f32>();
        if rate == 48_000.0 {
            // First samples of the odd output from the desktop firmware's Part::Process,
            // after its pickup has settled. Same external impulse, patch and 220 Hz note.
            let reference = [
                0.042832177,
                0.15569814,
                0.19442506,
                0.048549626,
                -0.11997861,
                -0.13995212,
                -0.07294464,
                -0.028900908,
            ];
            for (&actual, expected) in normal[64..].iter().zip(reference) {
                assert!((actual - expected).abs() < 0.0002, "{actual} vs {expected}");
            }
        }
        let window = rate as usize / 10;
        assert!(energy(&normal[..window]) > energy(&normal[normal.len() - window..]));
        // The odd output contains the fundamental. Project its tail onto the
        // requested pitch and the two adjacent semitones.
        let tail = &normal[window..3 * window];
        let power = |hz: f64| {
            let (mut re, mut im) = (0., 0.);
            for (i, &value) in tail.iter().enumerate() {
                let (sin, cos) = (i as f64 * std::f64::consts::TAU * hz / rate).sin_cos();
                re += f64::from(value) * cos;
                im += f64::from(value) * sin;
            }
            re * re + im * im
        };
        assert!(
            power(220.) > power(207.65).max(power(233.08)),
            "pitch at {rate} Hz"
        );
    }
}
