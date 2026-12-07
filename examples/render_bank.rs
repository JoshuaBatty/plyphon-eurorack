//! Render the bundled instruments to raw interleaved f32 little-endian files.
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use plyphon::{AddAction, Options, SynthDef, ROOT_GROUP_ID};
use plyphon_eurorack::{register, SYNTHDEFS};

const OUTPUTS: usize = 8;
const FRAMES: usize = 16_384;

fn stereo_input(rate: u32) -> Vec<f32> {
    (0..FRAMES)
        .flat_map(|i| {
            let pulse = if i % 211 < 64 { 0.4 } else { 0. };
            let wave = ((i as f32 * 173. * std::f32::consts::TAU) / rate as f32).sin() * 0.35;
            [pulse, wave]
        })
        .collect()
}

fn patch(def: &mut SynthDef, alternate: bool) {
    for param in &mut def.params {
        let name = param.name.as_str();
        // These reference patches leave the optional note, velocity and Edges gate inputs unplugged.
        if (matches!(name, "input_note" | "input_level")
            || (def.name == "eurorack.edges" && name.starts_with("input_gate_")))
            && param.default < 0.
        {
            continue;
        }
        if name.starts_with("input_") {
            let pulse = ["clock", "gate", "strum", "trigger", "reset"]
                .iter()
                .any(|key| name.contains(key));
            param.default = (OUTPUTS + usize::from(alternate && !pulse)) as f32;
        } else if alternate {
            match name {
                "shape" | "brightness" | "spread" | "position" | "bias_a" => param.default = 0.83,
                "reverse" | "model" => param.default = 1.,
                _ => {}
            }
        }
    }
}

fn render(def: SynthDef, rate: u32, input: &[f32]) -> Vec<f32> {
    let (mut host, mut events, mut world) = plyphon::engine(Options {
        sample_rate: f64::from(rate),
        input_channels: 2,
        output_channels: OUTPUTS,
        ..Default::default()
    });
    register(host.registry_mut());
    let name = def.name.clone();
    host.add_synthdef(def);
    host.synth_new(&name, ROOT_GROUP_ID, AddAction::Tail)
        .unwrap();
    let mut out = vec![0.; FRAMES * OUTPUTS];
    world.fill_duplex(&mut out, OUTPUTS, input, 2);
    while let Some(event) = events.poll() {
        assert!(
            !matches!(event, plyphon::Event::SynthFailed { .. }),
            "{name} {event:?}"
        );
    }
    assert!(out.iter().all(|s| s.is_finite()), "{name} {rate}");
    out
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("pass an output directory"),
    );
    fs::create_dir_all(&dir)?;
    for rate in [44100, 48000, 96000] {
        let input = stereo_input(rate);
        for (alternate, label) in [(false, "default"), (true, "modulated")] {
            for (mut def, _, _) in plyphon::synthdef::read::parse(SYNTHDEFS).unwrap() {
                let name = def.name.clone();
                patch(&mut def, alternate);
                let out = render(def, rate, &input);
                if !alternate {
                    assert!(
                        out.iter().any(|s| s.abs() > 1e-5),
                        "{name} {rate} is silent"
                    );
                }
                let mut file = BufWriter::new(File::create(
                    dir.join(format!("{name}-{rate}-{label}.f32le")),
                )?);
                for sample in out {
                    file.write_all(&sample.to_le_bytes())?;
                }
                file.flush()?;
            }
        }
    }
    Ok(())
}
