"""Print Marbles X/Y reference frames using a pinned eurorack checkout."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile


def render(source, learning):
    with tempfile.TemporaryDirectory() as temp:
        build = Path(temp)
        settings = (source / "marbles/settings.cc").read_text()
        start = settings.index("const Scale preset_scales[6]")
        end = settings.index("\n};", start) + 3
        (build / "marbles_presets.inc").write_text(settings[start:end])
        exe = build / ("reference.exe" if os.name == "nt" else "reference")
        files = [
            "marbles/random/x_y_generator.cc", "marbles/random/output_channel.cc",
            "marbles/random/lag_processor.cc", "marbles/random/quantizer.cc",
            "marbles/random/t_generator.cc", "marbles/ramp/ramp_extractor.cc",
            "marbles/resources.cc", "stmlib/dsp/units.cc",
        ]
        subprocess.run([
            os.environ.get("CXX", "c++"), "-std=c++14", "-DTEST", "-O2",
            "-ffp-contract=off", "-I", str(build), "-I", str(source),
            str(Path(__file__).with_suffix(".cc")), *(str(source / file) for file in files),
            "-o", str(exe),
        ], check=True)
        subprocess.run([str(exe)] + (["learn"] if learning else []), check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("--learning", action="store_true", help="print learned-scale pitch offsets")
    args = parser.parse_args()
    render(args.upstream, args.learning)
