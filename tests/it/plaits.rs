use super::collection::render_at;

#[test]
fn trigger_and_level_follow_the_original_stereo_voice() {
    // Original signed DAC words from tests/reference/plaits_lpg.cc.
    let references = [
        [
            [1, 1],
            [1, 1],
            [17, -6],
            [-338, 272],
            [1175, 223],
            [1662, -20026],
            [14158, -15515],
            [-13142, -17759],
            [-6531, 3287],
            [11308, -8338],
            [16755, -14784],
            [-15194, 14318],
            [-6860, 4246],
        ],
        [
            [45, 59],
            [-161, -8562],
            [716, -8410],
            [-2328, -93],
            [1358, 884],
            [-3465, -9568],
            [-1703, -9950],
            [-1779, -6980],
            [-310, -2369],
            [16229, -8048],
            [16493, -13847],
            [-15203, 14363],
            [-6890, 4268],
        ],
    ];
    for (i, words) in references.into_iter().enumerate() {
        let trigger = i == 0;
        let mut cv = [0.; 1920];
        cv[24..240].fill(if trigger { 1. } else { 0.2 });
        if trigger {
            cv[960] = 1.;
        } else {
            cv[960..1104].fill(0.8);
        }
        let params = [
            ("model", 1.),
            ("input_lpg", 2.),
            ("lpg_mode", (i + 1) as f32),
            ("decay", 0.25),
            ("lpg_colour", 0.3),
        ];
        let out = render_at("eurorack.plaits", &params, &cv, 2, 47872.34, 16);
        assert_eq!(
            out,
            render_at("eurorack.plaits", &params, &cv, 2, 47872.34, 128)
        );
        for (frame, pair) in [
            24, 71, 72, 86, 121, 211, 287, 570, 955, 1017, 1065, 1175, 1680,
        ]
        .into_iter()
        .zip(words)
        {
            for (lane, word) in pair.into_iter().enumerate() {
                // Undo the graph's 0.35 gain and apply the original additive output gain and DAC polarity.
                let converted = 1 + (out[2 * frame + lane] * (-32767. * 0.8 / 0.35)) as i32;
                assert!(
                    (converted - word).abs() <= 1,
                    "mode {i}, frame {frame}, lane {lane}: {converted} vs {word}"
                );
            }
        }
    }
}

#[test]
fn fm_tracks_short_triggers_and_level_control_at_host_rates() {
    for rate in [44100., 96000.] {
        let mut cv = [0.; 4096];
        let mut short = cv;
        short[35] = 0.7;
        cv[35..100].fill(0.7);
        let render = |mode, signal: &[f32], decay, colour| {
            render_at(
                "eurorack.plaits",
                &[
                    ("input_lpg", 2.),
                    ("lpg_mode", mode),
                    ("decay", decay),
                    ("lpg_colour", colour),
                ],
                signal,
                2,
                rate,
                64,
            )
        };
        let ping = render(1., &short, 0., 0.);
        assert_eq!(ping, render(1., &cv, 0., 0.));
        assert!(ping[..(35 + rate as usize / 1000) * 2]
            .iter()
            .all(|&x| x == 0.));
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
        let long = render(1., &cv, 1., 0.);
        assert!(energy(&long[4096..]) > 2. * energy(&ping[4096..]));
        cv.fill(0.5);
        let filtered = render(2., &cv, 0.5, 0.);
        let clear = render(2., &cv, 0.5, 1.);
        let dry = render(0., &cv, 0.5, 0.);
        // Full colour removes filtering. A half-scale CV settles to the Plaits compressed gain.
        let expected = 1.3 * 0.5 / (0.3 + 0.5);
        for (&actual, &raw) in clear[4096..].iter().zip(&dry[4096..]) {
            assert!((actual - raw * expected).abs() < 0.00001);
        }
        assert!(filtered[4096..]
            .iter()
            .zip(clear[4096..].iter())
            .any(|(a, b)| (a - b).abs() > 0.005));
    }
}

#[test]
fn five_input_plaits_unit_keeps_its_continuous_outputs() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        input_channels: 1,
        output_channels: 2,
        sample_rate: 48000.,
        block_size: 64,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.plaits")
        .unwrap();
    def.units
        .iter_mut()
        .find(|unit| unit.name == "EurorackOscillatorVoice")
        .unwrap()
        .inputs
        .truncate(5);
    host.add_synthdef(def);
    host.synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut out = vec![0.; 1024];
    world.fill_duplex(&mut out, 2, &[0.; 512], 1);
    while let Some(event) = events.poll() {
        assert!(!matches!(event, plyphon::Event::SynthFailed { .. }));
    }
    assert_eq!(
        out,
        render_at("eurorack.plaits", &[], &[0.; 512], 2, 48000., 64)
    );
}
