"""Build the public SynthDef bank and its control metadata from the instrument folders."""

import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import textwrap

ROOT = Path(__file__).resolve().parents[1]
INSTRUMENTS = ROOT / "src" / "instruments"
BANK = ROOT / "synthdefs" / "eurorack.scsyndef"
METADATA = BANK.with_suffix(".json")


def build(sclang, temp):
    ids = (INSTRUMENTS / "bank.txt").read_text(encoding="utf-8").splitlines()
    folders = {path.name for path in INSTRUMENTS.iterdir() if path.is_dir()}
    if set(ids) != folders or len(ids) != len(folders):
        raise ValueError("bank.txt must list every instrument folder exactly once")
    if not all(re.fullmatch(r"[a-z][a-z0-9_]*", name) for name in ids):
        raise ValueError("Invalid instrument ID in bank.txt")

    config = temp / "sclang.yaml"
    config.write_text(
        "includePaths: [" + json.dumps((ROOT / "src").as_posix()) + "]\n"
        "excludeDefaultPaths: false\n",
        encoding="utf-8",
    )
    subprocess.run(
        [sclang, "-D", "-l", str(config), str(ROOT / "tools/build_bank.scd"),
         str(INSTRUMENTS), str(temp)],
        check=True, timeout=120, env={**os.environ, "QT_QPA_PLATFORM": "offscreen"},
    )

    records = []
    descriptions = []
    for instrument in ids:
        name = f"eurorack.{instrument}"
        record = (temp / f"{name}.scsyndef").read_bytes()
        if record[:10] != struct.pack(">4sIH", b"SCgf", 2, 1):
            raise ValueError(f"Expected one version 2 SynthDef for {name}")
        records.append(record[10:])

        source = (INSTRUMENTS / instrument / "controls.json").read_text(encoding="utf-8").strip()
        metadata = json.loads(source)
        graph_controls = (temp / f"{instrument}.controls").read_text(encoding="utf-8").split()
        controls = [param["name"] for param in metadata["params"]]
        if metadata["name"] != name or controls != graph_controls or len(set(controls)) != len(controls):
            raise ValueError(f"Metadata and compiled control names or order differ for {name}")
        descriptions.append(textwrap.indent(source, "    "))

    binary = struct.pack(">4sIH", b"SCgf", 2, len(records)) + b"".join(records)
    metadata = '{\n  "version": 1,\n  "defs": [\n' + ",\n".join(descriptions) + "\n  ]\n}\n"
    return binary, metadata


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sclang", default="sclang", help="SuperCollider language executable")
    parser.add_argument("--check", action="store_true", help="Compare against the shipped bank and metadata")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        binary, metadata = build(args.sclang, Path(temp))

    changed = []
    if not BANK.exists() or BANK.read_bytes() != binary:
        changed.append(BANK)
        if not args.check:
            BANK.write_bytes(binary)
    if not METADATA.exists() or METADATA.read_text(encoding="utf-8") != metadata:
        changed.append(METADATA)
        if not args.check:
            METADATA.write_text(metadata, encoding="utf-8")
    if args.check and changed:
        parser.exit(1, "Rebuild required for " + ", ".join(path.name for path in changed) + "\n")
    print("SynthDef bank and control metadata are up to date.")


if __name__ == "__main__":
    main()
