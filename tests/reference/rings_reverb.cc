// Build like rings_fm.cc. The last checkpoints include both modulated delay loops.
#include <cstdio>
#include "rings/dsp/part.h"
#include "stmlib/utils/random.h"

int main() {
  static rings::Part parts[4];
  static uint16_t reverb[32768];
  constexpr int frames = 24576;
  static float in[frames], out[frames], aux[frames];
  for (int mode = 0; mode < 4; ++mode) {
    auto& part = parts[mode];
    stmlib::Random::Seed(0x21);
    part.Init(reverb);
    part.set_model(rings::RESONATOR_MODEL_STRING_AND_REVERB);
    rings::Patch patch = {};
    patch.brightness = mode < 2 ? .41f : .75f;
    patch.damping = mode < 2 ? .28f : .79f;
    patch.structure = mode < 2 ? .25f : .93f;
    patch.position = mode < 2 ? .2f : .75f;
    rings::PerformanceState p = {};
    p.tonic = 57.f;
    p.internal_exciter = mode % 2;
    in[96] = p.internal_exciter ? 0.f : .5f;
    in[6144] = p.internal_exciter ? 0.f : -.35f;
    for (int i = 0; i < frames; i += 24) {
      p.strum = i == 96 || i == 6144;
      part.Process(p, patch, in+i, out+i, aux+i, 24);
    }
    std::printf("%d", mode);
    for (int i : {101, 233, 739, 2189, 4583, 6211, 8387, 12011, 18013, 24019})
      std::printf(" %.9g %.9g", out[i], aux[i]);
    std::printf("\n");
  }
}
