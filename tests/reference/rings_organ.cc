// Build with -O2 -ffp-contract=off -DTEST, rings/{resources,dsp/string_synth_part}.cc
// and stmlib/dsp/units.cc from the pinned checkout.
#include <cstdio>
#include "rings/dsp/string_synth_part.h"

int main() {
  static rings::StringSynthPart part;
  static uint16_t memory[32768];
  part.Init(memory);
  rings::PerformanceState p = {};
  p.tonic = 57.0f;
  rings::Patch patch = {};
  constexpr int voices[] = {1, 3, 4, 2, 1, 4};
  for (int mode = 0; mode < 6; ++mode) {
    part.set_fx(static_cast<rings::FxType>(mode));
    part.set_polyphony(voices[mode]);
    p.chord = (mode * 2);
    patch.position = mode % 2 ? 0.95f : 0.35f;
    patch.brightness = mode * .2f;
    patch.damping = mode == 5 ? 1.f : mode * .15f;
    for (int i = 0; i < 3840; i += 24) {
      p.strum = i % 384 == 96;
      p.note = (i / 384) % 5 - 2;
      float in[24] = {}, out[24], aux[24];
      if (p.strum) in[5] = .75f;
      part.Process(p, patch, in, out, aux, 24);
      if (i % 192 == 96)
        std::printf("%.9g %.9g %.9g %.9g\n", out[5], aux[5], out[17], aux[17]);
    }
  }
}
