// Print PCM output pairs from the original Warps frequency shifter.
#include <algorithm>
#include <cstdio>
#include "warps/dsp/modulator.h"

int main() {
  const float patches[][6] = {
    {1, .9f, 0, 1, 0, 1}, {1, .1f, .071f, 0, .8f, .7f},
    {2, .65f, .16f, .4f, .3f, 1}, {3, .84f, -.04f, .8f, .7f, .8f},
    {4, .25f, 0, 0, .2f, 1}, {4, .2f, .23f, .73f, .9f, .6f}
  };
  const int probes[] = {0, 1, 7, 19, 37, 58, 59, 60, 64, 87, 119, 120,
                        191, 239, 320, 411, 511, 639, 661, 719};
  static warps::Modulator engine[6];
  for (int patch = 0; patch < 6; ++patch) {
    const float* v = patches[patch];
    auto& mod = engine[patch];
    mod.Init(96000);
    auto* p = mod.mutable_parameters();
    p->carrier_shape = int(v[0]) % 4;
    p->frequency_shift_pot = v[1];
    p->frequency_shift_cv = v[2];
    p->phase_shift = std::max(0.f, std::min(1.f, v[1] + v[2]));
    p->modulation_parameter = v[3];
    p->channel_drive[0] = v[4];
    p->channel_drive[1] = v[5];
    for (int k = 0; k < 6; ++k) printf(k ? " %.9g" : "%.9g", v[k]);
    int probe = 0;
    for (int base = 0; base < 720; base += 60) {
      warps::ShortFrame in[60], out[60];
      for (int j = 0; j < 60; ++j) {
        int i = base + j;
        in[j].l = (i * 1237 + i / 7) % 32749 - 16374;
        in[j].r = (i * 877 + i / 19) % 28672 - 14336;
      }
      mod.ProcessEasterEgg(in, out, 60);
      while (probe < 20 && probes[probe] < base + 60) {
        const auto y = out[probes[probe++] - base];
        printf(" %d %d", int(y.l), int(y.r));
      }
    }
    putchar('\n');
  }
}
