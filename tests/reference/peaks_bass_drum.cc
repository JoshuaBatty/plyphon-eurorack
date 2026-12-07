// Build against the pinned Eurorack checkout, with -DTEST -fwrapv and its
// peaks/drums/bass_drum.cc and peaks/resources.cc. Run to print both channels.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <vector>
#include "peaks/drums/bass_drum.h"

uint64_t reference(int rate, int channel, uint16_t* controls) {
  constexpr int frames = 8192;
  const int edges[][6] = {{7, 121, 197, 2999, 3004, 6741},
                          {19, 65, 517, 2505, 5821, 6179}};
  std::vector<peaks::GateFlags> flags((frames * 48000 + rate - 1) / rate);
  for (int i : edges[channel]) flags[(i * 48000 + rate - 1) / rate] = peaks::GATE_FLAG_RISING;
  std::vector<int16_t> audio(flags.size());
  peaks::BassDrum drum{};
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
  uint16_t settings[][4] = {{32768, 65535, 32768, 32768}, {0, 0, 0, 0},
                            {65535, 54321, 65535, 65535}};
  for (auto& knobs : settings) {
    for (int rate : {44100, 48000, 96000}) {
      std::printf("%d %016llx %016llx\n", rate,
          (unsigned long long)reference(rate, 0, knobs),
          (unsigned long long)reference(rate, 1, knobs));
    }
  }
}
