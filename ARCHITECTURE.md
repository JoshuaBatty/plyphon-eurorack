# Architecture

Each instrument owns one folder under `src/instruments/<id>/`. The
[coverage table](README.md#module-coverage) links to all 27. Start with
[Shades](src/instruments/shades) for a graph-only utility or
[Braids](src/instruments/braids) for a voice with native Rust processing.

## What belongs in a port

Port the signal path a Plyphon patch can hear or use to modulate another
software instrument.
This includes oscillators, filters, envelopes, clocks, gates and the tables
those algorithms read. Use the upstream repository as the reference for
the sound and for any optional comparison tests. Leave firmware images,
board support, device startup, panel scanning and embedded build tooling
upstream. Building and rendering this crate must work without a firmware
checkout or an embedded toolchain.

The Rust host owns the audio engine and its buffers. A host with Python
scripting can translate notes and automation into Plyphon control changes
or sampled gate and modulation streams. Keep the instrument interface
usable from a plain Rust host as well.

Keep each pull request under 5,000 added and deleted lines combined,
including generated text. Split large instruments by independently testable
signal path or synthesis model. Document which modes a port implements in
the README coverage table.

## Inside an instrument

| File | What to edit here |
| --- | --- |
| `<id>.scd` | The signal path. The file evaluates to one SuperCollider `SynthDef` named `eurorack.<id>`. |
| `controls.json` | Display name, signal roles, units and control ranges. List parameters in the graph's declaration order. |
| `mod.rs` | Rust sample processing specific to this instrument, when needed. |
| `Eurorack*.sc` | The SuperCollider declaration for a native unit, when needed. Its inputs and outputs must match the Rust registration. |
| `tables/` | Packed lookup data used by this instrument's native code. Keep the import recipe in `tools/import_tables.py` and list the source in the [upstream notices](licenses/README.md). |

Keep the crate licence at the root. Store upstream notices in `licenses/` and link them from its README.

Keep a new algorithm in the instrument that uses it. Move code to
`src/dsp/` when a second instrument uses the same processing. Keep the
controls, routing and any differences in sound with the respective instruments.

- Rings and Elements use the same [modal resonator](src/dsp/modal_resonator)
  and tuning tables. Rings shares a filtered delay loop between its dispersive
  string and eight sympathetic strings. Both sympathetic modes use the same
  delay bank. Quantized tuning selects one of eleven voicings for each voice count.
  Each nine-input Rings unit reserves
  64 KiB for its eight delay lines when the graph is built. The original
  eight-input layout still runs the modal and dispersive string models. The
  twelve-input layout reserves one part for up to four voices and shares it
  with the monophonic delay bank when polyphony is set to one.
- Elements and Rings share filter tuning, pickup weights and the stereo reverb
  delay network. The Elements voice uses 52 straight modes, eight bowed
  delay lines and its own modulation taps at 32 kHz. The extended unit adds
  a reed delay, an air diffuser and a per-synth random generator shared by
  the bow, air and strike sources. They update in 16-sample batches.
- Clouds and Beads use the same [stereo grain buffer](src/dsp/grain_buffer).
  Each instrument owns its grain window. The buffer applies that window for
  the lifetime of each grain.
- Plaits and the modal resonator use the same interpolated table reader in
  [`src/dsp/mod.rs`](src/dsp/mod.rs). Braids and Plaits own separate oscillator
  implementations and tables.
- Shades, Blinds and Veils build their switched output jacks with a shared
  [SuperCollider graph helper](src/dsp/mixer/EurorackMixer.sc). Each
  instrument supplies its channel signals, jack settings and output limit.

## Loading the bank

The Rust crate exposes `register`, `UNITS`, `SYNTHDEFS` and `METADATA` in
[`src/lib.rs`](src/lib.rs). Hosts register the native units, then load the
compiled definitions. Keep unit names, channel counts, definition IDs,
control names, defaults and output order stable when rearranging internals.
A graph that uses existing units needs only its graph and metadata files.

[`bank.txt`](src/instruments/bank.txt) sets the order of definitions and
metadata. To add an instrument, append its folder name, update the README
coverage table and add a patch test under `tests/it/`. For a new native
unit, also declare its Rust module in `src/instruments/mod.rs` or
`src/dsp/mod.rs` and register its name and input/output counts in
`src/lib.rs`. Allocate processing buffers when building the unit so that
audio rendering can reuse them.

## Rebuild and verify

Use Python 3 and SuperCollider's `sclang` to rebuild after editing a graph
or its controls. The builder checks the folder inventory and compares each
compiled definition's controls with its metadata. Commit both generated
files under `synthdefs/` when they change. Rust consumers use those files
directly. The reference bank was built with SuperCollider 3.14.1.

```sh
python tools/build_bank.py
python tools/build_bank.py --check
cargo fmt --all --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Pass `--sclang /path/to/sclang` if the compiler is outside your shell's
search path. The builder loads the crate's unit declarations for that run.

For a layout change, run the same render example on both revisions with
the same Rust toolchain, platform and locked dependencies. Use a fresh output
directory for each run. The example writes eight interleaved output channels
as little-endian floats. It exercises each instrument at 44.1, 48 and 96 kHz
with a pulse patch and a second patch using a sine input and alternate controls.

```sh
# On the reference revision
cargo run --locked --example render_bank -- /path/to/before
# On the revised branch
cargo run --locked --example render_bank -- /path/to/after
git diff --no-index --quiet -- /path/to/before /path/to/after
```

A zero exit status from the last command means every rendered byte matches.
