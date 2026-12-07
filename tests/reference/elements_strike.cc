// Filtered audio and palm-mute envelopes from the original Elements exciter.
#include <cstdio>
#include <cstring>
#include "elements/dsp/exciter.h"

int main() {
  using namespace elements;
  const float patches[][4] = {
    {1, 0, 0, 0}, {1, 0.5f, 0.67f, 0}, {2, 0, 0.5f, 0.75f}, {2, 0.125f, 1, 0}
  };
  const int probes[] = {127,128,129,130,134,141,160,190,191,192,193,196,210,
                        252,254,255,256,257,260,271,310,383,384,400,431,432,
                        433,464,495,496,510,511,512,557,558,559,560,561,562,600};
  for (auto& patch : patches) {
    Exciter exciter;
    exciter.Init();
    exciter.set_model(patch[0] == 1 ? EXCITER_MODEL_MALLET : EXCITER_MODEL_PLECTRUM);
    exciter.set_parameter(patch[1]);
    exciter.set_timbre(patch[2]);
    exciter.set_signature(patch[3]);
    printf("%.0f %.9g %.9g %.9g", patch[0], patch[1], patch[2], patch[3]);
    int probe = 0;
    bool previous = false;
    for (int i = 0; i < 608; i += 16) {
      bool gate = (i >= 128 && i < 192) || i == 384 || (i >= 432 && i < 480);
      uint8_t flags = gate ? EXCITER_FLAG_GATE : 0;
      if (gate && !previous) flags |= EXCITER_FLAG_RISING_EDGE;
      if (!gate && previous) flags |= EXCITER_FLAG_FALLING_EDGE;
      previous = gate;
      float out[16];
      exciter.Process(flags, out, 16);
      while (probe < int(sizeof(probes) / sizeof(*probes)) && probes[probe] < i + 16) {
        printf(" %.9g %.9g", out[probes[probe] - i], exciter.damping());
        ++probe;
      }
    }
    putchar('\n');
  }
}
