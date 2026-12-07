// Generate the checkpoints in tests/it/voices.rs from the pinned desktop firmware.
// Build from the eurorack source directory with a C++ compiler, -DTEST -I.,
// this file, braids/{resources,digital_oscillator}.cc, plaits/resources.cc,
// plaits/dsp/engine/additive_engine.cc, rings/resources.cc,
// rings/dsp/{part,string,resonator,fm_voice}.cc and stmlib/{dsp/units,utils/random}.cc.
#include <cstdio>
#include "stmlib/utils/random.h"
#include "braids/digital_oscillator.h"
#include "plaits/dsp/engine/additive_engine.h"
#include "rings/dsp/part.h"

int main() {
  constexpr int block = 16;
  constexpr int frames = 512;
  uint8_t sync[frames + 24] = {};
  sync[64] = 1;
  int16_t samples[frames + 24] = {};
  static braids::DigitalOscillator digital[5];
  const braids::DigitalOscillatorShape shapes[] = {
    braids::OSC_SHAPE_FM, braids::OSC_SHAPE_FEEDBACK_FM,
    braids::OSC_SHAPE_CHAOTIC_FEEDBACK_FM, braids::OSC_SHAPE_TRIPLE_RING_MOD,
    braids::OSC_SHAPE_TOY
  };
  for (int i = 0; i < 5; ++i) {
    auto& engine = digital[i];
    engine.Init();
    engine.set_shape(shapes[i]);
    for (int start = 0; start < frames; start += 24) {
      engine.set_pitch(69 * 128);
      engine.set_parameters(24575, 16384);
      engine.Render(sync + start, samples + start, 24);
    }
    printf("Braids %d:", i + 2);
    for (int k : {64, 68, 81, 112, 148, 210, 307, 455}) printf(" %d", samples[k]);
    printf("\n");
  }

  float out[frames + 12] = {}, aux[frames + 12] = {};
  static plaits::AdditiveEngine additive;
  float memory[128] = {};
  stmlib::BufferAllocator allocator(memory, sizeof(memory));
  additive.Init(&allocator);
  additive.Reset();
  plaits::EngineParameters knobs = {};
  knobs.note = 57.f;
  knobs.harmonics = 0.4f;
  knobs.timbre = 0.35f;
  knobs.morph = 0.5f;
  bool enveloped = false;
  for (int k = 0; k < frames; k += 12)
    additive.Render(knobs, out + k, aux + k, 12, &enveloped);
  printf("Plaits:");
  for (int k : {0, 12, 25, 71, 150, 257, 403})
    printf(" [%.9g, %.9g]", out[k], aux[k]);
  printf("\n");

  static rings::Part part;
  static uint16_t reverb[32768];
  part.Init(reverb);
  part.set_model(rings::RESONATOR_MODEL_STRING);
  rings::Patch patch = {};
  patch.structure = .25f;
  patch.brightness = .5f;
  patch.damping = .3f;
  patch.position = .25f;
  rings::PerformanceState performance = {};
  performance.tonic = 57.f;
  float excitation[frames] = {};
  excitation[64] = .5f;
  for (int k = 0; k < frames; k += block)
    part.Process(performance, patch, excitation + k, out + k, aux + k, block);
  printf("Rings:");
  for (int k : {65, 68, 73, 123, 128, 283, 288, 344, 499})
    printf(" [%.9g, %.9g]", out[k], aux[k]);
  printf("\n");
  static rings::Part sympathetic[2];
  constexpr int length = 3072;
  float impulse[length] = {}, main[length], pickup[length];
  patch.structure = .4f;
  for (int internal = 0; internal <= 1; ++internal) {
    auto& engine = sympathetic[internal];
    engine.Init(reverb);
    engine.set_model(rings::RESONATOR_MODEL_SYMPATHETIC_STRING);
    stmlib::Random::Seed(0x21);
    performance.internal_exciter = internal;
    impulse[96] = internal ? 0.f : .5f;
    for (int k = 0; k < length; k += 24) {
      performance.strum = internal && k == 96;
      engine.Process(performance, patch, impulse + k, main + k, pickup + k, 24);
    }
    printf("Rings sympathetic %d:", internal);
    for (int k : {97, 104, 151, 318, 557, 1000, 1512, 2501})
      printf(" [%.9g, %.9g]", main[k], pickup[k]);
    printf("\n");
  }
}
