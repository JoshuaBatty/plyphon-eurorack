// Build with -std=c++17 -O2 -ffp-contract=off -DTEST, the Eurorack include
// path and tides2/{poly_slope_generator,resources}.cc. Run to print the hashes.
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#define private public
#include "tides2/poly_slope_generator.h"
#undef private

void render(int rate, int schedule) {
  tides::PolySlopeGenerator generator;
  generator.Init();
  tides::RampGenerator<4> ramps;
  ramps.Init();
  stmlib::HysteresisQuantizer2 quantizer;
  quantizer.Init(21, 0.05f, false);
  float frequency = 0.01f;
  stmlib::GateFlags gate = 0;
  uint64_t raw = 14695981039346656037ull, shaped = raw;
  const float boundaries[] = {10.5f, 11.02f, 11.08f, 10.98f, 10.92f, 0.f, 21.f};
  const float pitches[] = {1591.5f, 3899.25f, 821.125f};
  for (int s = 0; s < 49; ++s) {
    bool audio = schedule == 1 || (schedule == 2 && (s / 3) % 2 != 0);
    auto range = audio ? tides::RANGE_AUDIO : tides::RANGE_CONTROL;
    float shift = (s < 42 ? std::min(s, 41 - s) + 0.5f : boundaries[s - 42]) / 21.f;
    float target = pitches[s % 3] / rate;
    float peak = schedule == 2 ? 0.25f : 0.5f;
    for (int frame = 0; frame < 512; frame += 8) {
      stmlib::GateFlags flags[8];
      tides::PolySlopeGenerator::OutputSample samples[8];
      int row = quantizer.Process(shift);
      ramps.set_next_ratio(audio ? generator.audio_ratio_table_[row] : generator.control_ratio_table_[row]);
      stmlib::ParameterInterpolator fm(&frequency, target, size_t(8));
      for (int j = 0; j < 8; ++j) {
        int n = s * 512 + frame + j;
        flags[j] = gate = stmlib::ExtractGateFlags(gate, n % 1301 >= 1273 || n == 19);
        float f = fm.Next();
        if (audio) ramps.Step<tides::RAMP_MODE_LOOPING, tides::OUTPUT_MODE_FREQUENCY, tides::RANGE_AUDIO, false>(f, &peak, gate, 0.f);
        else ramps.Step<tides::RAMP_MODE_LOOPING, tides::OUTPUT_MODE_FREQUENCY, tides::RANGE_CONTROL, false>(f, &peak, gate, 0.f);
        for (int lane = 0; lane < 4; ++lane) {
          float phase = ramps.phase(lane);
          uint32_t bits;
          std::memcpy(&bits, &phase, sizeof(bits));
          raw = (raw ^ bits) * 1099511628211ull;
          // The standalone patch applies its own slope and shape to the phases.
          float value = std::min(phase / peak, (1.f - phase) / (1.f - peak));
          if (schedule == 2) value *= value;
          shaped = (shaped ^ uint32_t(std::round(value * 65535.f))) * 1099511628211ull;
        }
      }
      generator.Render(tides::RAMP_MODE_LOOPING, tides::OUTPUT_MODE_FREQUENCY, range,
                       target, peak, 0.5f, 0.5f, shift, flags, nullptr, samples, 8);
      for (int i = 0; i < 4; ++i) assert(generator.ramp_generator_.phase(i) == ramps.phase(i));
    }
  }
  std::printf("%d %d %016llx %016llx\n", rate, schedule, (unsigned long long)raw, (unsigned long long)shaped);
}

int main() {
  for (int rate : {44100, 48000, 96000}) for (int schedule : {0, 1, 2}) render(rate, schedule);
}
