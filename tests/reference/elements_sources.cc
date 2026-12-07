// Build with the same original Elements sources as elements_body.cc.
#include <array>
#include <cstdio>
#include "elements/dsp/part.h"
#include "elements/resources.h"
#include "stmlib/utils/random.h"

int main() {
  constexpr int frames = 6144;
  static elements::Part parts[9];
  static elements::Exciter noise;
  static uint16_t memory[32768];
  static float bow_in[frames], strike_in[frames], main[frames], aux[frames];
  constexpr std::array<int, 9> models = {1,1,1,4,1,2,3,4,0};
  constexpr int checkpoints[] = {3,99,107,156,327,819,1132,1511,1540,1679,2557,4129,5923};
  for (size_t n = 0; n < models.size(); ++n) {
    auto& part = parts[n];
    part.Init(memory);
    auto* p = part.mutable_patch();
    int model = models[n];
    float shape = n == 7 ? 0.875f : 0.25f;
    p->exciter_bow_level = n == 0 || n == 7 ? 0.85f : 0.f;
    p->exciter_blow_level = n == 1 ? 0.48f : n == 2 || n == 7 ? 0.96f : 0.f;
    p->exciter_strike_level = n == 8 || n < 3 ? 0.f : 0.94f;
    p->exciter_strike_meta = model == 4 ? shape * 0.4f : (1.f + model + shape) / 5.f;
    p->exciter_strike_timbre = 0.625f;
    p->exciter_signature = 0.375f;
    p->exciter_envelope_shape = n == 7 ? 0.25f : 1.f;
    p->exciter_bow_timbre = 0.7f;
    p->exciter_blow_meta = 0.75f;
    p->exciter_blow_timbre = 0.625f;
    p->resonator_geometry = 0.28f;
    p->resonator_damping = 0.54f;
    p->resonator_position = 0.32f;
    p->resonator_brightness = 0.62f;
    p->space = n == 7 ? 0.95f : 0.03f;
    elements::PerformanceState state = {};
    state.note = 57.f;
    state.strength = n == 7 ? 0.8f : 0.5f;
    std::fill_n(bow_in, frames, 0.f);
    std::fill_n(strike_in, frames, 0.f);
    if (n == 7) { bow_in[257] = 0.4f; strike_in[631] = -0.35f; }
    if (n == 8) {
      // The original Voice's strike meta excludes the general-purpose noise
      // exciter. Feed that original exciter into an otherwise silent Part.
      stmlib::Random::Seed(0x21);
      noise.Init();
      noise.set_model(elements::EXCITER_MODEL_NOISE);
      noise.set_parameter(shape);
      noise.set_timbre(p->exciter_strike_timbre);
      for (int i = 0; i < frames; i += 16) {
        for (int j = 0; j < 32; ++j) stmlib::Random::GetWord(); // Bow and air.
        noise.Process(0, strike_in + i, 16);
        for (int j = 0; j < 16; ++j) {
          int strength = i == 0 ? (j + 1) * 8 : 128;
          strike_in[i+j] *= elements::lut_accent_gain_coarse[strength] *
              elements::lut_accent_gain_fine[0] * (0.64f * 1.25f * 1.5f);
        }
      }
    }
    stmlib::Random::Seed(0x21);
    for (int i = 0; i < frames; i += 16) {
      state.gate = (i >= 96 && i < 1024) || (i >= 1536 && i < 4608);
      part.Process(state, bow_in+i, strike_in+i, main+i, aux+i, 16);
    }
    std::printf("%zu", n);
    for (int i : checkpoints) std::printf(" %.9g %.9g", main[i], aux[i]);
    std::printf("\n");
  }
}
