// Build with -std=c++17 -O2 -DTEST -fwrapv, the pinned Eurorack include path,
// frames/keyframer.cc and frames/resources.cc. Run to print one hash per lane.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include "frames/keyframer.h"

namespace frames {
struct GainTap {
  static uint16_t ConvertToDacCode(uint16_t gain, uint8_t response) {
    gains[lane++ % 4] = gain;
    return Keyframer::ConvertToDacCode(gain, response);
  }
  static inline uint16_t gains[4]{};
  static inline unsigned lane = 0;
};
}
// Capture the linear VCA commands and still run the real DAC conversion.
#define Keyframer GainTap
#include "frames/poly_lfo.cc"
#undef Keyframer

bool enabled(int s) { return s != 12 && s != 13 && s != 24; }

std::array<uint16_t, 5> controls(int s) {
  const uint16_t rates[] = {65535, 43210, 58000, 0, 59817};
  const uint16_t shape_offsets[] = {32768, 0, 65535, 17777, 51000};
  const uint16_t spreads[] = {32768, 49152, 22222, 65535, 0, 30745, 32767};
  const uint16_t coupling[] = {32768, 0, 65535, 8192, 55323, 32767};
  return {rates[s % 5], uint16_t(s == 15 ? 65535 : (s * 4096 + s * 107) & 65535),
          shape_offsets[s % 5], spreads[s % 7], coupling[s % 6]};
}

void render(int rate, frames::PolyLfo& lfo) {
  lfo.Init();
  uint64_t hash[4] = {14695981039346656037ull,14695981039346656037ull,
                       14695981039346656037ull,14695981039346656037ull};
  uint64_t tick = 0;
  const uint64_t period = uint64_t(rate) * 2248;
  for (int n = 0; n < 42 * 512; ++n) {
    // Capture the last VCA command at or before this host sample.
    while (tick * period <= uint64_t(n) * 72000000) {
      int s = tick * period / (512ull * 72000000);
      if (enabled(s)) {
        auto p = controls(s);
        lfo.set_shape(p[1]); lfo.set_shape_spread(p[2]);
        lfo.set_spread(p[3]); lfo.set_coupling(p[4]);
        lfo.Render(p[0]);
        for (int i = 0; i < 4; ++i) assert(lfo.level(i) == frames::GainTap::gains[i] >> 8);
      }
      ++tick;
    }
    if (enabled(n / 512)) {
      for (int i = 0; i < 4; ++i) {
        hash[i] = (hash[i] ^ frames::GainTap::gains[i]) * 1099511628211ull;
      }
    }
  }
  std::printf("%d", rate);
  for (auto h : hash) std::printf(" %016llx", (unsigned long long)h);
  std::puts("");
}

int main() {
  constexpr std::array<int, 4> rates = {24000, 44100, 48000, 96000};
  static frames::PolyLfo lfos[rates.size()]; // Start from zero-initialized phases.
  for (size_t i = 0; i < rates.size(); ++i) render(rates[i], lfos[i]);
}
