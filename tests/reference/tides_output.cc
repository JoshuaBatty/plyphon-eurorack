// Build with -std=c++17 -O2 -DTEST -fwrapv, the pinned Eurorack include path,
// and tides/resources.cc. Run to print the reference rows for the public patch.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <vector>
#define private public
#include "tides/generator.h"
#undef private
#include "tides/resources.h"

// The open-filter endpoint reads its next coefficient with zero weight.
namespace tides { static uint32_t cutoff_with_guard[LUT_CUTOFF_SIZE + 1]; }
#define lut_cutoff cutoff_with_guard
#include "tides/generator.cc"
#undef lut_cutoff

void render(int rate, int period, int slope, int shape, int smoothness) {
  constexpr int frames = 16384;
  float frequency = float(rate) / period;
  auto pitch = int16_t(std::round(128.0 * (69.0 + 12.0 * std::log2(frequency / 440.0))));
  static tides::Generator g;  // The original generator expects zero-initialized storage.
  g.Init();
  g.set_range(pitch < 0 ? tides::GENERATOR_RANGE_MEDIUM : tides::GENERATOR_RANGE_HIGH);
  g.pitch_ = pitch;
  g.set_shape(shape);
  g.set_slope(slope);
  g.set_smoothness(smoothness);
  uint8_t flags[tides::kBlockSize]{};
  tides::GeneratorSample warmup[tides::kBlockSize]{};
  if (pitch < 0) g.ProcessControlRate(flags, warmup, tides::kBlockSize);
  else g.ProcessAudioRate(flags, warmup, tides::kBlockSize);

  // The public graph supplies a variable-slope ramp at the host rate.
  std::vector<tides::GeneratorSample> signal((frames * 48000 + rate - 1) / rate);
  float increment = frequency * float(1.0 / rate);
  float peak = (slope + 32768) / 65536.f;
  for (size_t t = 0; t < signal.size(); ++t) {
    int host = t * rate / 48000;
    float phase = float(std::fmod(host * double(increment), 1.0));
    float triangle = std::min(phase / peak, (1.f - phase) / (1.f - peak));
    float curve = std::pow(triangle, std::exp2(-shape / 16384.f));
    signal[t].unipolar = std::round(curve * 32767.f);
    signal[t].bipolar = std::min(32767.f, std::round((curve * 2.f - 1.f) * 32768.f));
  }
  for (size_t t = 0; t < signal.size(); t += tides::kBlockSize) {
    g.ProcessFilterWavefolder(signal.data() + t, std::min(tides::kBlockSize, signal.size() - t));
  }
  uint64_t hash[2] = {14695981039346656037ull, 14695981039346656037ull};
  for (int i = 0; i < frames; ++i) {
    int begin = i * 48000, end = begin + 48000;
    int64_t sum[2]{};
    for (int t = begin / rate; t * rate < end; ++t) {
      int width = std::min(end, (t + 1) * rate) - std::max(begin, t * rate);
      sum[0] += int64_t(signal[t].unipolar) * width;
      sum[1] += int64_t(signal[t].bipolar) * width;
    }
    for (int lane : {0, 1}) {
      float scale = lane == 0 ? 65535.f : 32768.f;
      float sample = float(double(sum[lane]) / (48000.0 * scale));
      uint16_t word = uint16_t(int32_t(std::round(sample * scale)));
      hash[lane] = (hash[lane] ^ word) * 1099511628211ull;
    }
  }
  std::printf("%d %d %d %d %d %016llx %016llx\n", rate, period, slope, shape, smoothness,
              (unsigned long long)hash[0], (unsigned long long)hash[1]);
}

int main() {
  std::copy_n(tides::lut_cutoff, LUT_CUTOFF_SIZE, tides::cutoff_with_guard);
  tides::cutoff_with_guard[LUT_CUTOFF_SIZE] = tides::lut_cutoff[LUT_CUTOFF_SIZE - 1];
  const int patches[][4] = {{128, 0, 0, -32768}, {16384, 0, 0, -16384},
      {128, 0, 0, -8192}, {128, 0, 0, 0}, {256, -16384, -16384, 16384},
      {32, 16384, -32768, 32767}, {16384, -16384, 0, 32767}};
  for (auto& p : patches) for (int rate : {44100, 48000, 96000}) {
    render(rate, p[0], p[1], p[2], p[3]);
  }
}
