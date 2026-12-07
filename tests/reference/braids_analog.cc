// Run against the pinned eurorack checkout. Build with -DTEST -I. and link
// braids/{macro_oscillator,analog_oscillator,digital_oscillator,resources}.cc
// and stmlib/utils/random.cc.
#include <cstdio>
#include <cstdlib>
#include "braids/macro_oscillator.h"

// Pass a MacroOscillatorShape. An optional second argument adds repeated strikes.
int main(int argc, char** argv) {
  static braids::MacroOscillator osc;
  osc.Init();
  osc.set_shape(argc > 1
      ? static_cast<braids::MacroOscillatorShape>(std::atoi(argv[1]))
      : braids::MACRO_OSC_SHAPE_CSAW);
  const int settings[][3] = {
    {45*128 + 7, 0, 0}, {69*128, 25971, 16384},
    {105*128 + 1, 31247, 32767}, {116*128 + 13, 17, 8500},
    {92*128 + 59, 10649, 24003}, {58*128, 32767, 32767}
  };
  // Run long enough for the Morse keyer to reach and sound multiple symbols.
  const int count = argc > 1 && std::atoi(argv[1]) == braids::MACRO_OSC_SHAPE_QUESTION_MARK
      ? 96000 : 3072;
  for (const auto& p : settings) {
    uint32_t hash = 2166136261u;
    for (int frame = 0; frame < count; frame += 24) {
      uint8_t sync[24] = {};
      int16_t out[24];
      switch ((frame / 24) % 4) {
        case 0: sync[4] = sync[9] = sync[14] = sync[23] = 1; break;
        case 1: sync[1] = sync[8] = sync[21] = 1; break;
        case 2: sync[22] = 1; break;
      }
      if (argc > 2 && (frame / 24 == 17 || frame / 24 == 82)) osc.Strike();
      osc.set_pitch(p[0]);
      // At maximum scan the original wave-line code reads past its 64 entries.
      // Keep this comparison inside the defined range of the reference.
      int timbre = (argc > 1 && std::atoi(argv[1]) == braids::MACRO_OSC_SHAPE_WAVE_LINE
                    && p[1] == 32767) ? 32000 : p[1];
      osc.set_parameters(timbre, p[2]);
      osc.Render(sync, out, 24);
      for (auto sample : out) hash = (hash ^ uint16_t(sample)) * 16777619u;
    }
    std::printf("%d %08x\n", p[0], unsigned(hash));
  }
}
