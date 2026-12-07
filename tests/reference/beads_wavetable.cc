// Stereo samples from the original Beads grain, with a guard for bank L at wave 15.
#include <algorithm>
#include <cmath>
#include <cstdio>
#include "beads/dsp/frame.h"
#include "beads/resources.h"
#include "stmlib/dsp/units.h"
namespace beads { static int16_t guarded_waves[WAV_INTEGRATED_WAVES_SIZE + 260]; }
#define wav_integrated_waves guarded_waves
#include "beads/dsp/wavetable_grain.h"
#undef wav_integrated_waves

int main() {
  using namespace beads;
  std::copy_n(wav_integrated_waves, WAV_INTEGRATED_WAVES_SIZE, guarded_waves);
  const int probes[] = {7,19,67,159,255,256,318,321,395,511,512,623,642,701,899,
                        1217,1511,1855,2181,2789,3201,4095};
  const int shifts[] = {4, 6, 7, 16};
  const int rates[] = {44100, 48000, 96000};
  for (int patch = 0; patch < 13; ++patch) {
    const int bank = std::min(patch, 11);
    const int quality = patch >= 11 ? 3 : patch % 4;
    const int rate = rates[patch % 3];
    const float pitch = patch % 2 ? -7.125f : 12.f;
    const float time = patch == 12 ? 1.f : patch == 11 ? std::nextafter(1.f, 0.f)
                                  : patch == 0 ? 0.f : 0.37f;
    const float scatter = patch > 0 && patch < 11 ? 0.75f : 0.f;
    printf("%d %d %d %.9g %.9g %.9g", bank, quality, rate, pitch, time, scatter);
    WavetableGrain grains[2];
    for (auto& g : grains) g.Init(rate);
    uint32_t seed = 1;
    int probe = 0;
    for (int i = 0; i < 4096; ++i) {
      if (i == 7 || i == 641) {
        const bool second = i == 641;
        seed = seed * 1664525u + 1013904223u;
        float pan = (float(seed >> 8) / 16777216.f - 0.5f) * scatter;
        float wave = std::max(0.f, std::min(1.f, (second ? 0.78f : time) + 0.25f * pan));
        float hz = stmlib::SemitonesToRatio(second ? 3.f : pitch) * 130.81f;
        grains[second].Start(second ? (bank + 1) % 12 : bank,
             shifts[second ? (quality + 1) % 4 : quality], wave, hz * (1.f / rate),
             std::round(0.03f * rate), 0.62f, second ? 1.f / std::sqrt(2.f) : 1.f,
             0.5f + pan, 0.f);
      }
      FloatFrame out = {};
      for (auto& g : grains) g.Render(&out, i >= 256 && i < 512);
      if (i == probes[probe]) {
        printf(" %.9g %.9g", out.l, out.r);
        ++probe;
      }
    }
    putchar('\n');
  }
}
