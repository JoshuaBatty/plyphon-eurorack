// Build with the original Elements sources listed in elements_body.cc.
#include <cstdio>
#include "elements/dsp/part.h"

int main() {
  constexpr int frames = 6144;
  static elements::Part parts[4];
  static uint16_t memory[32768];
  static float blow[frames], strike[frames], main[frames], aux[frames];
  blow[257] = .45f; strike[997] = -.55f;
  for (int n = 0; n < 4; ++n) {
    auto& part = parts[n];
    part.Init(memory);
    part.set_easter_egg(true);
    auto* p = part.mutable_patch();
    p->exciter_bow_level = .2f + .2f*n;
    p->exciter_blow_level = n == 1 ? 0.f : .75f;
    p->exciter_strike_level = n == 0 ? 0.f : .875f;
    p->exciter_bow_timbre = .75f;
    p->exciter_blow_meta = .625f; p->exciter_blow_timbre = .375f;
    p->exciter_strike_meta = .75f; p->exciter_strike_timbre = .625f;
    p->exciter_signature = .25f;
    p->exciter_envelope_shape = n * .25f + .125f;
    p->resonator_damping = .54f;
    p->resonator_position = .125f + n * .25f;
    p->resonator_geometry = .25f * n;
    p->resonator_brightness = .44f;
    p->space = n < 2 ? .03f : n == 2 ? .65f : .99f;
    elements::PerformanceState state = {};
    state.note = 57.f; state.strength = n == 3 ? .75f : .5f;
    for (int i=0; i<frames; i+=16) {
      state.gate = (i >= 96 && i < 1024) || (i >= 1536 && i < 4608);
      part.Process(state, blow+i, strike+i, main+i, aux+i, 16);
    }
    std::printf("%d",n);
    for(int i: {3,99,107,156,259,327,819,1001,1132,1511,1540,1679,2557,4129,5923})
      std::printf(" %.9g %.9g", main[i], aux[i]);
    std::printf("\n");
  }
}
