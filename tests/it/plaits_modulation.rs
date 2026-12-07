use super::collection::render_at;

#[test]
fn plaits_internal_modulation_tracks_the_original_voice() {
    let depths = [
        [1., 0., 0.],
        [-0.64, 0., 0.],
        [0., 0.8, 0.],
        [0., -1., 0.],
        [0., 0., 0.9],
        [0., 0., -0.75],
        [0.35, -0.65, 0.5],
    ];
    let mut gates = [0.; 3072];
    gates[24..144].fill(1.);
    gates[612] = 1.;
    for (i, row) in include_str!("../reference/plaits_modulation.txt")
        .lines()
        .enumerate()
    {
        let model = [7., 4., 17., 23.][i / 7];
        let [pitch, timbre, morph] = depths[i % 7];
        let settings = [
            ("model", model),
            ("lpg_mode", 1.),
            ("input_lpg", 2.),
            ("frequency", 220.),
            ("harmonics", 0.3),
            ("timbre", 0.47),
            ("morph", 0.58),
            ("decay", (i % 3) as f32 * 0.4),
            ("lpg_colour", 0.65),
            ("pitch_modulation", pitch),
            ("timbre_modulation", timbre),
            ("morph_modulation", morph),
        ];
        let out = render_at("eurorack.plaits", &settings, &gates, 2, 47872.34, 64);
        let mut expected = row
            .split_whitespace()
            .skip(1)
            .map(|v| v.parse::<i16>().unwrap());
        for frame in [71, 73, 89, 147, 231, 473, 659, 691, 1069, 2015, 3053] {
            for lane in 0..2 {
                // Undo the original output driver's voltage inversion and normalization.
                let x = (1. - f32::from(expected.next().unwrap())) / 32767.;
                let err = (out[2 * frame + lane] / 0.35 - x).abs();
                assert!(
                    err < 1.1 / 32767.,
                    "patch {i}, frame {frame}, output {lane}: diff {err}"
                );
            }
        }
        assert!(expected.next().is_none());
    }
}

#[test]
fn plaits_envelope_depths_follow_short_gates_across_render_blocks() {
    let mut gates = [0.; 1536];
    gates[101] = 1.;
    gates[779] = 1.;
    for rate in [44100., 48000., 96000.] {
        for model in [0., 1., 2., 3., 4., 7., 15., 17.] {
            let params = [
                ("model", model),
                ("input_lpg", 2.),
                ("lpg_mode", 1.),
                ("pitch_modulation", -0.55),
                ("timbre_modulation", 0.7),
                ("morph_modulation", -0.4),
            ];
            let out = render_at("eurorack.plaits", &params, &gates, 2, rate, 16);
            assert_eq!(
                out,
                render_at("eurorack.plaits", &params, &gates, 2, rate, 128),
                "model {model} at {rate} Hz"
            );
            assert!(out.iter().all(|x| x.is_finite()) && out.iter().any(|x| x.abs() > 1e-4));
            let unmodulated = render_at("eurorack.plaits", &params[..3], &gates, 2, rate, 16);
            assert!(out
                .iter()
                .zip(unmodulated)
                .any(|(a, b)| (a - b).abs() > 0.001));
        }
    }
}

#[test]
fn plaits_depth_edits_use_the_current_decay_on_a_held_note() {
    use plyphon::{AddAction, Options, ROOT_GROUP_ID};
    use plyphon_eurorack::{register, SYNTHDEFS};
    let render = |depth: f32, hit: bool| {
        let (mut host, _events, mut world) = plyphon::engine(Options {
            sample_rate: 48000.,
            block_size: 64,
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
        for (name, value) in [("input_lpg", 2.), ("lpg_mode", 1.), ("decay", 0.8)] {
            let index = def.param_index(name).unwrap();
            def.params[index].default = value;
        }
        let amount = def.param_index("pitch_modulation").unwrap();
        host.add_synthdef(def);
        let node = host
            .synth_new("eurorack.plaits", ROOT_GROUP_ID, AddAction::Tail)
            .unwrap();
        let input = [f32::from(hit); 256];
        let mut stereo = [0.; 512];
        world.fill_duplex(&mut stereo, 2, &input, 1);
        host.set_control(node, amount, depth).unwrap();
        world.fill_duplex(&mut stereo, 2, &input, 1);
        stereo
    };
    let up = render(1., true);
    let down = render(-1., true);
    for i in 0..2 {
        assert!(up[i..]
            .iter()
            .step_by(2)
            .zip(down[i..].iter().step_by(2))
            .any(|(a, b)| (a - b).abs() > 0.01));
    }
    assert_eq!(render(1., false), render(-1., false));
}
