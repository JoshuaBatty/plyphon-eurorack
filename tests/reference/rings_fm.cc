// Build with -O2 -ffp-contract=off -DTEST, the Eurorack include path,
// rings/resources.cc, rings/dsp/{part,string,resonator,fm_voice}.cc and
// stmlib/{dsp/units,utils/random}.cc.
#include <cmath>
#include <cstdio>
#include "rings/dsp/part.h"

int main() {
  static rings::Part parts[4];
  uint16_t reverb[32768] = {};
  for (int mode = 0; mode < 4; ++mode) {
    auto& part = parts[mode];
    part.Init(reverb);
    part.set_model(rings::RESONATOR_MODEL_FM_VOICE);
    rings::Patch patch = {};
    patch.brightness = .64f;
    patch.damping = mode == 3 ? 1.f : .33f;
    patch.structure = mode % 2 ? .37f : .81f;
    patch.position = mode < 2 ? .19f : .86f;
    rings::PerformanceState p = {};
    p.tonic = 57.f;
    p.internal_exciter = mode % 2 == 0;
    constexpr int length = 3072;
    float in[length] = {}, out[length], aux[length];
    for (int i = 0; i < length; ++i) {
      if (!p.internal_exciter && mode != 3 && i%521 < 91)
        in[i] = (float(i%27) - 13.f)*.018f;
    }
    for (int i = 0; i < length; i += 24) {
      p.strum = i == 96 || i == 1512;
      part.Process(p, patch, in+i, out+i, aux+i, 24);
    }
    std::printf("%d", mode);
    for (int i : {35, 102, 137, 279, 743, 1501, 1603, 2117, 3021})
      std::printf(" %.9g %.9g", out[i], aux[i]);
    std::printf("\n");
  }
}
