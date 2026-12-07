"""Run the original Edges noise sample loops with a desktop output buffer.

Usage: python3 edges_noise.py /path/to/pinned/eurorack [c++]
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path


def definition(source, signature):
    body = source.split(signature, 1)[1].split("\n}", 1)[0]
    return signature + body + "\n}"


def main(root, compiler="c++"):
    edges = (root / "edges/digital_oscillator.cc").read_text()
    header = (root / "edges/digital_oscillator.h").read_text()
    portable = (root / "avrlibx/utils/op.h").read_text().split("#else")[-1]
    resources = (root / "edges/resources.cc").read_text()
    words = re.search(r"lut_res_oscillator_increments\[\] PROGMEM = (\{.*?\});", resources, re.S)[1]
    preamble = """
#include <cstdint>
#include <cstdio>
#define DISALLOW_COPY_AND_ASSIGN(x)
namespace avrlibx { struct uint24_t { uint16_t integral; uint8_t fractional; }; }
using namespace avrlibx;
"""
    # Expose the sample methods without the AVR renderer's program-memory dispatch.
    header = header.replace('#include "avrlibx/avrlibx.h"', '').replace(" private:", " public:")
    operations = ["uint24_t U24Add(", "uint24_t U24ShiftRight(", "uint16_t U16ShiftRight4(",
                  "uint8_t U8ShiftLeft4(", "uint16_t U16U8MulShift8(", "uint8_t U15ShiftRight7("]
    source = preamble + header + "\n".join(definition(portable, "static inline " + op) for op in operations)
    source += "\nnamespace edges {\nconst uint16_t lut_res_oscillator_increments[] = " + words + ";\n"
    source += """
struct ResourcesManager {
  template<class T, class I> static T Lookup(const T* table, I index) { return table[index]; }
};
constexpr uint8_t kAudioBlockSize = 16;
struct { uint32_t hash; void Overwrite(uint16_t code) { hash = (hash ^ code) * 16777619u; } } audio_buffer;
"""
    source += edges[edges.index("static const uint8_t kMaxZone"):edges.index("void DigitalOscillator::ComputePhaseIncrement")]
    for method in ["ComputePhaseIncrement", "RenderNoise", "RenderNoiseNES"]:
        source += definition(edges, "void DigitalOscillator::" + method + "()") + "\n"
    source += """
} // namespace edges
int main() {
  using namespace edges;
  for (int pitch : {45*128, 69*128+7, 113*128, 124*128+15}) {
    for (auto shape : {OSC_PITCHED_NOISE, OSC_NES_NOISE_LONG, OSC_NES_NOISE_SHORT}) {
      static DigitalOscillator oscillators[12];
      static int i;
      auto& oscillator = oscillators[i++];
      oscillator.Init();
      oscillator.UpdatePitch(pitch, shape);
      oscillator.ComputePhaseIncrement();
      audio_buffer.hash = 2166136261u;
      for (int frame = 0; frame < 16384; frame += kAudioBlockSize) {
        if (shape == OSC_PITCHED_NOISE) oscillator.RenderNoise(); else oscillator.RenderNoiseNES();
      }
      printf("%d %d %08x\\n", pitch, int(shape), unsigned(audio_buffer.hash));
    }
  }
}
"""
    with tempfile.TemporaryDirectory() as directory:
        file = Path(directory) / "reference.cc"
        binary = file.with_suffix(".exe")
        file.write_text("#include <initializer_list>\n" + source)
        subprocess.run([compiler, "-std=c++17", "-O2", str(file), "-o", str(binary)], check=True)
        subprocess.run([binary], check=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]), *sys.argv[2:])
