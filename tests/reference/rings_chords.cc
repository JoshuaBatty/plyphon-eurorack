// Build with -O2 -ffp-contract=off -DTEST, the Eurorack include path,
// rings/resources.cc, rings/dsp/{part,string,resonator,fm_voice}.cc and
// stmlib/{dsp/units,utils/random}.cc. An optional path receives all stereo samples.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include "rings/dsp/part.h"
#include "stmlib/utils/random.h"

namespace rings {
extern float chords[kMaxPolyphony][kNumChords][kNumStrings];
}

int main(int argc, char** argv) {
  uint64_t hash = 14695981039346656037ull;
  for (const auto& row : rings::chords[0]) {
    for (float value : row) {
      uint32_t bits;
      std::memcpy(&bits, &value, sizeof(bits));
      hash = (hash ^ bits) * 1099511628211ull;
    }
  }
  std::printf("%016llx\n", (unsigned long long)hash);
  FILE* raw = argc == 2 ? std::fopen(argv[1], "wb") : nullptr;
  if (argc == 2 && !raw) return 1;
  static rings::Part parts[rings::kNumChords][2];
  uint16_t reverb[32768] = {};
  constexpr int length = 3072;
  for (int chord = 0; chord < rings::kNumChords; ++chord) {
    for (int internal = 0; internal <= 1; ++internal) {
      auto& part = parts[chord][internal];
      part.Init(reverb);
      part.set_model(rings::RESONATOR_MODEL_SYMPATHETIC_STRING_QUANTIZED);
      rings::Patch patch = {};
      patch.structure = chord * .1f;
      patch.brightness = .5f;
      patch.damping = .3f;
      patch.position = .25f;
      rings::PerformanceState performance = {};
      performance.tonic = 57.f;
      performance.chord = chord;
      performance.internal_exciter = internal;
      stmlib::Random::Seed(0x21);
      float input[length] = {}, out[length], aux[length];
      if (!internal) {
        input[96] = .5f;
        input[1560] = -.35f;
      }
      for (int frame = 0; frame < length; frame += 24) {
        performance.strum = internal && (frame == 96 || frame == 1560);
        part.Process(performance, patch, input + frame, out + frame, aux + frame, 24);
      }
      if (raw) for (int frame = 0; frame < length; ++frame) {
        const float stereo[] = {out[frame], aux[frame]};
        std::fwrite(stereo, sizeof(float), 2, raw);
      }
      std::printf("%d %d", chord, internal);
      for (auto channel : {out, aux}) {
        for (int frame : {104, 318, 557, 1000, 1512, 1793, 2501, 3021})
          std::printf(" %.9g", channel[frame]);
        double squares = 0.;
        for (int i = 0; i < length; ++i) squares += double(channel[i]) * channel[i];
        std::printf(" %.9g", std::sqrt(squares / length));
      }
      std::printf("\n");
    }
  }
  if (raw) std::fclose(raw);
}
