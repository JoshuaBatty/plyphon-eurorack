"""Run the original Edges sample loops with a desktop output buffer.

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


def interpolation(source, bits):
    """Execute the original interpolation assembly on byte registers in host C++."""
    name = "InterpolateSample" + ("16" if bits == 16 else "")
    body = definition(source, f"static inline uint{bits}_t {name}(")
    instructions = re.findall(r'^\s*"(\w+) ([^"]+)"\s*"\\n\\t"', body, re.M)
    assert instructions
    # r16:r17 is the result, r18 is scratch, r20:r21 is the table base
    # (offset zero in this array) and r22:r23 contains the 16-bit phase.
    aliases = {"%0": 16, "%1": 18, "%A2": 20, "%A3": 22, "%B3": 23}
    def register(operand):
        return int(operand[1:]) if operand.startswith("r") else aliases[operand]

    lines = ["uint8_t r[32] = {}; unsigned v, carry = 0;",
             "r[22] = phase; r[23] = phase >> 8;"]
    for op, operands in instructions:
        parts = operands.split(", ")
        d = register(parts[0])
        s = register(parts[1]) if len(parts) == 2 and parts[1] != "z+" else None
        if op == "movw":
            lines.append(f"r[{d}] = r[{s}]; r[{d+1}] = r[{s+1}];")
        elif op == "mov":
            lines.append(f"r[{d}] = r[{s}];")
        elif op in ("add", "adc"):
            lines.append(f"v = r[{d}] + r[{s}] + " + ("carry;" if op == "adc" else "0;"))
            lines.append(f"r[{d}] = v; carry = v >> 8;")
        elif op == "lpm":
            lines.append(f"v = r[30] + 256 * r[31]; r[{d}] = table[v++]; r[30] = v; r[31] = v >> 8;")
        elif op == "mul":
            lines.append(f"v = r[{d}] * r[{s}]; r[0] = v; r[1] = v >> 8;")
        elif op == "com":
            lines.append(f"r[{d}] = ~r[{d}];")
        elif op == "eor":
            lines.append(f"r[{d}] ^= r[{s}];")
        else:
            raise ValueError(op)
    lines.append("return r[16]" + (" + 256 * r[17];" if bits == 16 else ";"))
    return body.split("{")[0] + "{\n" + "\n".join(lines) + "\n}\n"


def main(root, compiler="c++"):
    edges = (root / "edges/digital_oscillator.cc").read_text()
    header = (root / "edges/digital_oscillator.h").read_text()
    arithmetic = (root / "avrlibx/utils/op.h").read_text()
    portable = arithmetic.split("#else")[-1]
    resources = (root / "edges/resources.cc").read_text()
    preamble = """
#include <cstdint>
#include <cstdio>
#define DISALLOW_COPY_AND_ASSIGN(x)
#define PROGMEM
#define pgm_read_word(p) (*(p))
using prog_uint8_t = uint8_t;
using prog_uint16_t = uint16_t;
using prog_uint32_t = uint32_t;
namespace avrlibx { struct uint24_t { uint16_t integral; uint8_t fractional; }; }
using namespace avrlibx;
"""
    # Expose the sample methods without the AVR renderer's program-memory dispatch.
    header = header.replace('#include "avrlibx/avrlibx.h"', '').replace(" private:", " public:")
    operations = ["uint24_t U24Add(", "uint24_t U24ShiftRight(", "uint16_t U16ShiftRight4(",
                  "uint8_t U8ShiftLeft4(", "uint16_t U16U8MulShift8(", "uint8_t U15ShiftRight7(",
                  "uint8_t U8Swap4(", "uint16_t U8U8Mul("]
    source = preamble + header + "\n".join(definition(portable, "static inline " + op) for op in operations)
    source += definition(arithmetic, "static inline uint8_t U8AddClip(")
    source += "\nnamespace edges {\n"
    source += resources[resources.index("const prog_uint16_t lut_res_timer_count"):resources.rindex("}")]
    source = source.replace("65536,", "uint16_t(65536),")
    resource_ids = (root / "edges/resources.h").read_text()
    source += "\n".join(re.findall(r"^#define WAV_RES_BANDLIMITED_.*", resource_ids, re.M)) + "\n"
    source += interpolation(edges, 8) + interpolation(edges, 16)
    source += definition(edges, "static inline uint16_t InterpolateTwoTables(")
    source += """
struct ResourcesManager {
  template<class T, class I> static T Lookup(const T* table, I index) { return table[index]; }
};
constexpr uint8_t kAudioBlockSize = 16;
struct { uint32_t hash; void Overwrite(uint16_t code) { hash = (hash ^ code) * 16777619u; } } audio_buffer;
"""
    source += edges[edges.index("static const uint8_t kMaxZone"):edges.index("void DigitalOscillator::ComputePhaseIncrement")]
    for method in ["ComputePhaseIncrement", "RenderNoise", "RenderNoiseNES", "RenderSine", "RenderBandlimitedTriangle"]:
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
  for (auto shape : {OSC_TRIANGLE, OSC_NES_TRIANGLE, OSC_SINE}) {
    static DigitalOscillator oscillators[3];
    static int j;
    auto& osc = oscillators[j++];
    osc.Init();
    audio_buffer.hash = 2166136261u;
    int segment = 0;
    for (int zone = 0; zone < 8; ++zone) {
      for (int offset : {-1, 0, 7 * 128 + 13}) {
        int pitch = (12 + 16 * zone) * 128 + offset;
        if (pitch > 125 * 128) continue;
        osc.UpdatePitch(pitch, shape);
        osc.ComputePhaseIncrement();
        const uint8_t crush[] = {0, 128, 129, 175, 255};
        osc.set_cv_pw(crush[segment++ % 5]);
        for (int i = 0; i < 512; i += kAudioBlockSize) {
          if (shape == OSC_SINE) osc.RenderSine(); else osc.RenderBandlimitedTriangle();
        }
      }
    }
    printf("waveform %d %08x\\n", int(shape), unsigned(audio_buffer.hash));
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
