// Build with -DTEST -I. and one of -DRESOURCE_MODEL=4, 18 or 21. Link the
// matching Plaits engine and resources, stmlib units/random and (for 18) fm/*.cc.
#include <algorithm>
#include <cstdio>
#include "plaits/resources.h"
#if RESOURCE_MODEL == 4
#include "plaits/dsp/engine/wavetable_engine.h"
using Engine = plaits::WavetableEngine;
#elif RESOURCE_MODEL == 18
#include "plaits/dsp/engine2/six_op_engine.h"
using Engine = plaits::SixOpEngine;
#else
#include "plaits/dsp/engine2/wave_terrain_engine.h"
using Engine = plaits::WaveTerrainEngine;
#endif

int main() {
  alignas(16) static uint8_t data[4096];
  if (RESOURCE_MODEL == 4) {
    std::fill_n(data, 64, 192);
    for (int i = 0; i < 132; ++i) {
      int x = (i % 128) - 64;
      int value = x * x * 6;
      data[64 + 2 * i] = value & 255;
      data[65 + 2 * i] = value >> 8;
    }
  } else if (RESOURCE_MODEL == 18) {
    for (int i = 0; i < 32; ++i)
      std::copy_n(&plaits::syx_bank_1[17 * 128], 128, &data[i * 128]);
  } else {
    for (int i = 0; i < 4096; ++i)
      data[i] = ((i / 64) ^ (i % 64)) * 4 - 126;
  }
  alignas(16) static char memory[65536];
  stmlib::BufferAllocator allocator(memory, sizeof(memory));
  static Engine engine;
  engine.Init(&allocator);
  engine.LoadUserData(data);
  engine.Reset();
  plaits::EngineParameters p = {};
  p.note = 57.f;
  p.harmonics = RESOURCE_MODEL == 4 ? 0.5f : 1.f;
  p.timbre = 0.8f;
  p.morph = 0.72f;
  p.trigger = plaits::TRIGGER_UNPATCHED;
  p.accent = 0.8f;
  bool enveloped = false;
  for (int i = 0; i < 6144; i += 12) {
    float out[12], aux[12];
    engine.Render(p, out, aux, 12, &enveloped);
    if (i % 384 == 0) std::printf("%.9g %.9g\n", out[8], aux[8]);
  }
}
