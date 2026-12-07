use plyphon::synthdef::{InputRef, UnitSpec};
use plyphon::{AddAction, Options, ROOT_GROUP_ID};
use plyphon_dsp::rate::Rate;
use plyphon_eurorack::{register, SYNTHDEFS};

fn render(rate: f32, block: usize, schedule: u32) -> [u64; 2] {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: f64::from(rate),
        block_size: block,
        input_channels: 1,
        output_channels: 8,
        ..Default::default()
    });
    register(host.registry_mut());
    let (mut def, _, _) = plyphon::synthdef::read::parse(SYNTHDEFS)
        .unwrap()
        .into_iter()
        .find(|(d, _, _)| d.name == "eurorack.tides2")
        .unwrap();
    // Keep the four public outputs and tap the four phase wires before shaping.
    let unit = def
        .units
        .iter()
        .position(|u| u.name == "EurorackTides2Ramps")
        .unwrap() as u32;
    let mut tap = vec![InputRef::Constant(4.)];
    tap.extend((0..4).map(|output| InputRef::Unit { unit, output }));
    def.units.push(UnitSpec::new("Out", Rate::Audio, tap, 0));
    let peak = if schedule == 2 { 0.25 } else { 0.5 };
    for (name, value) in [("input_reset", 8.), ("slope", peak), ("shape", peak)] {
        let i = def.param_index(name).unwrap();
        def.params[i].default = value;
    }
    let controls = ["mode", "shift", "frequency"].map(|p| def.param_index(p).unwrap());
    host.add_synthdef(def);
    let node = host
        .synth_new("eurorack.tides2", ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();

    let mut hashes = [14695981039346656037u64; 2];
    let boundaries = [10.5, 11.02, 11.08, 10.98, 10.92, 0., 21.];
    let mut out = [0.; 512 * 8];
    for s in 0..49 {
        let audio = schedule == 1 || (schedule == 2 && (s / 3) % 2 != 0);
        let row = if s < 42 {
            s.min(41 - s) as f32 + 0.5
        } else {
            boundaries[s - 42]
        };
        let hz = [1591.5, 3899.25, 821.125][s % 3];
        for (index, value) in controls
            .into_iter()
            .zip([if audio { 4. } else { 3. }, row / 21., hz])
        {
            host.set_control(node, index, value).unwrap();
        }
        let input: [f32; 512] = std::array::from_fn(|i| {
            let n = s * 512 + i;
            f32::from(n % 1301 >= 1273 || n == 19)
        });
        world.fill_duplex(&mut out, 8, &input, 1);
        for frame in out.as_chunks::<8>().0 {
            for i in 0..4 {
                let phase = frame[4 + i].to_bits();
                let shaped = (frame[i] * 65535.).round() as u32;
                for (hash, word) in hashes.iter_mut().zip([phase, shaped]) {
                    *hash = (*hash ^ u64::from(word)).wrapping_mul(1099511628211);
                }
            }
        }
    }
    while let Some(event) = events.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{event:?}"
        );
    }
    hashes
}

#[test]
fn tides2_looping_ratios_match_both_upstream_banks_through_edits_and_resets() {
    for row in include_str!("../reference/tides2_ratios.txt").lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        let rate = fields[0].parse().unwrap();
        let schedule = fields[1].parse().unwrap();
        let expected = [2, 3].map(|i: usize| u64::from_str_radix(fields[i], 16).unwrap());
        for block in [16, 64, 128] {
            assert_eq!(
                render(rate, block, schedule),
                expected,
                "{row}, block {block}"
            );
        }
    }
}
