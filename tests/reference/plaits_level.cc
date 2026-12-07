// Compile as plaits_modulation.cc against the complete original Plaits voice.
#include <cstdio>
#include "plaits/dsp/voice.h"
#include "stmlib/utils/random.h"

int main() {
  constexpr int models[] = {2, 21, 13};
  static plaits::Voice voices[3];
  alignas(16) static char memory[65536];
  int row = 0;
  for (int model : models) {
    stmlib::Random::Seed(0x21);
    stmlib::BufferAllocator allocator(memory, sizeof(memory));
    auto& voice = voices[row++];
    voice.Init(&allocator);
    plaits::Patch p = {};
    p.engine = model; p.note = 57.f; p.harmonics = .33f;
    p.timbre = .47f; p.morph = .58f; p.lpg_colour = .65f; p.decay = .4f;
    plaits::Modulations m = {};
    m.trigger_patched = true; m.level_patched = true;
    plaits::Voice::Frame out[3072];
    for (int i = 0; i < 3072; i += 12) {
      m.trigger = (i >= 24 && i < 228) || (i >= 612 && i < 1008) || (i >= 1548 && i < 1680);
      m.level = i < 36 ? 0.f : i < 528 ? .18f : i < 1200 ? .83f : i < 1944 ? .36f : 0.f;
      voice.Render(p, m, out+i, 12);
    }
    for (int i : {24,72,105,248,417,550,659,731,915,1053,1415,1623,1728,2025,3053})
      std::printf("%d %d\n", out[i].out, out[i].aux);
  }
}
