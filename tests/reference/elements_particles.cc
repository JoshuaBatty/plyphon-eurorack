// Print each particle impact and the filtered response from the Elements exciter.
#include <cstdio>
#include <cstring>
#include "elements/dsp/exciter.h"

int main() {
  using namespace elements;
  constexpr int frames = 122880;
  static float raw[frames], filtered[frames];
  for (float shape : {0.65f, 1.f}) {
    for (bool filter : {false, true}) {
      stmlib::Random::Seed(0x21);
      Exciter exciter;
      exciter.Init();
      exciter.set_model(EXCITER_MODEL_PARTICLES);
      exciter.set_parameter(shape);
      exciter.set_timbre(0.625f);
      bool previous = false;
      for (int i = 0; i < frames; i += 16) {
        bool gate = (i >= 128 && i < 88064) || (i >= 96000 && i < 112640);
        uint8_t flags = gate ? EXCITER_FLAG_GATE : 0;
        if (gate && !previous) flags |= EXCITER_FLAG_RISING_EDGE;
        if (!gate && previous) flags |= EXCITER_FLAG_FALLING_EDGE;
        previous = gate;
        if (filter) exciter.Process(flags, filtered + i, 16);
        else exciter.ProcessParticles(flags, raw + i, 16);
      }
    }
    for (int i = 0; i < frames; ++i) {
      if (raw[i] != 0.f) {
        printf("%.7g %d %.9g %.9g %.9g %.9g\n",
               shape, i, raw[i], filtered[i], filtered[i + 3], filtered[i + 11]);
      }
    }
  }
}
