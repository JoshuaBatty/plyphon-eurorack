// Build from the pinned eurorack checkout with -std=c++17 -O2 -include cstdio
// -DTEST -I., plaits/resources.cc, all plaits/dsp/*.cc files (recursively),
// stmlib/dsp/units.cc and stmlib/utils/random.cc. Pass the output fixture path.
#include <cstdio>
#include "plaits/dsp/voice.h"
#include "stmlib/utils/random.h"

int main(int argc, char** argv) {
  if (argc != 2) return 1;
  FILE* file = std::fopen(argv[1], "wb");
  if (!file) return 1;
  static plaits::Voice voices[2];
  for (int gate = 0; gate <= 1; ++gate) {
    float memory[8192] = {};
    stmlib::BufferAllocator allocator(memory, sizeof(memory));
    voices[gate].Init(&allocator);
    stmlib::Random::Seed(0x21);
    plaits::Patch patch = {};
    patch.engine = 17;
    patch.decay = 0.25f;
    patch.lpg_colour = 0.3f;
    plaits::Modulations mod = {};
    mod.trigger_patched = gate;
    const float settings[][4] = {
      {57, 0, 0.4f, 0.3f}, {81, 0.5f, 1, 0.65f}, {69, 0.9f, 0.7f, 0.43f}
    };
    for (const auto& s : settings) {
      patch.note = s[0]; patch.harmonics = s[1]; patch.timbre = s[2]; patch.morph = s[3];
      for (int i = 0; i < 384; i += 12) {
        mod.trigger = (i >= 24 && i < 60) || i == 240;
        plaits::Voice::Frame out[12];
        voices[gate].Render(patch, mod, out, 12);
        for (const auto& frame : out) {
          for (auto word : {frame.out, frame.aux}) {
            std::fputc(uint16_t(word) & 255, file);
            std::fputc(uint16_t(word) >> 8, file);
          }
        }
      }
    }
  }
  return std::fclose(file) != 0;
}
