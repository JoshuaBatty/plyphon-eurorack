// Build with -DTEST -fwrapv, the pinned Eurorack include path, peaks/resources.cc
// and peaks/drums/bass_drum.cc. For the snare use -DPEAKS_SNARE,
// peaks/drums/snare_drum.cc and stmlib/utils/random.cc instead.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <vector>
#ifdef PEAKS_SNARE
#include "peaks/drums/snare_drum.h"
#include "stmlib/utils/random.h"
using Drum = peaks::SnareDrum;
#elif defined(PEAKS_HAT)
#include "peaks/drums/high_hat.h"
using Drum = peaks::HighHat;
#elif defined(PEAKS_FM)
#include "peaks/drums/fm_drum.h"
#include "stmlib/utils/random.h"
using Drum = peaks::FmDrum;
#else
#include "peaks/drums/bass_drum.h"
using Drum = peaks::BassDrum;
#endif

uint64_t reference(int rate, int channel, uint16_t* controls) {
  constexpr int frames = 8192;
  const int edges[][6] = {{7, 121, 197, 2999, 3004, 6741},
                          {19, 65, 517, 2505, 5821, 6179}};
  const int ticks = (frames * 48000 + rate - 1) / rate;
  std::vector<peaks::GateFlags> flags((ticks + 3) & ~3);
  for (int i : edges[channel]) flags[(i * 48000 + rate - 1) / rate] = peaks::GATE_FLAG_RISING;
#ifdef PEAKS_SNARE
  for (int hit = 0; hit < 32; ++hit) {
    int i = 3300 + 3 * hit + channel;
    flags[(i * 48000 + rate - 1) / rate] = peaks::GATE_FLAG_RISING;
  }
#endif
  std::vector<int16_t> audio(flags.size());
#if defined(PEAKS_SNARE) || defined(PEAKS_FM)
  stmlib::Random::Seed(33 + channel);
#endif
  // The original DSP relies on static zero initialization of its oscillator phases.
  static Drum instances[24];
  static unsigned next_instance;
  Drum& drum = instances[next_instance++];
  drum.Init();
  drum.Configure(controls, peaks::CONTROL_MODE_FULL);
  drum.Process(flags.data(), audio.data(), audio.size());

  uint64_t hash = 14695981039346656037ull;
  for (int i = 0; i < frames; ++i) {
    int begin = i * 48000, end = begin + 48000;
    int64_t sum = 0;
    for (int t = begin / rate; t * rate < end; ++t) {
      int overlap = std::min(end, (t + 1) * rate) - std::max(begin, t * rate);
      sum += int64_t(audio[t]) * overlap;
    }
    float sample = float(double(sum) / (48000.0 * 32768.0));
    hash = (hash ^ uint16_t(int16_t(std::round(sample * 32768.f)))) * 1099511628211ull;
  }
  return hash;
}

int main() {
#if defined(PEAKS_HAT)
  uint16_t settings[][4] = {{0, 0, 0, 0}};
#elif defined(PEAKS_FM)
  uint16_t settings[][4] = {{0,0,0,0},{65535,65535,65535,65535},
                            {14321,39001,29005,32768},{26665,43000,50211,32767}};
#elif defined(PEAKS_SNARE)
  uint16_t settings[][4] = {{32768, 0, 32768, 32768}, {0, 0, 0, 0},
                            {65535, 65535, 65535, 65535}, {3198, 18453, 57343, 49151}};
#else
  uint16_t settings[][4] = {{32768, 65535, 32768, 32768}, {0, 0, 0, 0},
                            {65535, 54321, 65535, 65535}};
#endif
  for (auto& knobs : settings) {
    for (auto knob : knobs) std::printf("%u ", unsigned(knob));
    for (int rate : {44100, 48000, 96000}) {
      if (rate != 44100) std::putchar(' ');
      std::printf("%016llx %016llx",
          (unsigned long long)reference(rate, 0, knobs),
          (unsigned long long)reference(rate, 1, knobs));
    }
    std::puts("");
  }
}
