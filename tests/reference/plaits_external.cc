// Build as for plaits_modulation.cc. Switch the modulation jacks during a note.
#include <cstdio>
#include "plaits/dsp/voice.h"
#include "stmlib/utils/random.h"

int main() {
  constexpr int engines[] = {13, 7, 15};
  static plaits::Voice voices[3];
  alignas(16) static char memory[65536];
  for (int row = 0; row < 3; ++row) {
    stmlib::Random::Seed(0x21);
    stmlib::BufferAllocator allocator(memory, sizeof(memory));
    auto& voice = voices[row];
    voice.Init(&allocator);
    plaits::Patch p = {};
    p.engine = engines[row];
    p.note = 57.f; p.harmonics = .3f; p.timbre = .47f; p.morph = .58f;
    p.frequency_modulation_amount = 1.f;
    p.timbre_modulation_amount = -.8f;
    p.morph_modulation_amount = .7f;
    p.decay = .4f; p.lpg_colour = .65f;
    plaits::Modulations m = {};
    m.trigger_patched = true;
    for (int i = 0; i < 3072; i += 12) {
      m.trigger = (i % 384 < 96) ? 1.f : 0.f;
      m.frequency_patched = i < 1536;
      m.timbre_patched = i < 768 || i >= 1536;
      m.morph_patched = i >= 768;
      m.frequency = ((i / 12) % 5 - 2) * 4.f;
      m.timbre = ((i / 12) % 7 - 3) * .25f;
      m.morph = ((i / 12) % 3 - 1) * .7f;
      plaits::Voice::Frame out[12];
      voice.Render(p, m, out, 12);
      if ((i / 12) % 11 == 0) std::printf("%d %d\n", out[7].out, out[7].aux);
    }
  }
}
