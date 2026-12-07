// Stereo checkpoints from the original Plaits voice. From the pinned source root:
// c++ -std=c++17 -O2 -include cstdio -DTEST -I. /path/to/plaits_lpg.cc plaits/resources.cc \
//   $(find plaits/dsp -name '*.cc') stmlib/dsp/units.cc stmlib/utils/random.cc
#include <cstdio>
#include "plaits/dsp/voice.h"

int main() {
  static plaits::Voice voices[2];
  for (int level_mode = 0; level_mode < 2; ++level_mode) {
    float memory[8192] = {};
    stmlib::BufferAllocator allocator(memory, sizeof(memory));
    auto& voice = voices[level_mode];
    voice.Init(&allocator);
    plaits::Patch patch = {};
    patch.engine = 12;  // Additive engine.
    patch.note = 57.f;
    patch.harmonics = .4f;
    patch.timbre = .35f;
    patch.morph = .5f;
    patch.decay = .25f;
    patch.lpg_colour = .3f;
    plaits::Modulations mod = {};
    mod.trigger_patched = !level_mode;
    mod.level_patched = level_mode;
    plaits::Voice::Frame audio[1920];
    for (int i = 0; i < 1920; i += 12) {
      mod.trigger = (i >= 24 && i < 240) || i == 960 ? 1.f : 0.f;
      mod.level = i >= 24 && i < 240 ? .2f : (i >= 960 && i < 1104 ? .8f : 0.f);
      voice.Render(patch, mod, audio + i, 12);
    }
    printf("Plaits LPG %d:", level_mode);
    for (int i : {24, 71, 72, 86, 121, 211, 287, 570, 955, 1017, 1065, 1175, 1680}) {
      printf(" [%d, %d]", int(audio[i].out), int(audio[i].aux));
    }
    printf("\n");
  }
}
