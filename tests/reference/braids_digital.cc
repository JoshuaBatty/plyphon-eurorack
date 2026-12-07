// Run against the pinned eurorack checkout. Build with -DTEST -I. and link
// braids/digital_oscillator.cc, braids/resources.cc and stmlib/utils/random.cc.
#include <cstdio>
#include <cstdlib>
#include "braids/digital_oscillator.h"

// Pass the numeric DigitalOscillatorShape. A second argument adds four strikes per row.
int main(int argc, char** argv) {
  static braids::DigitalOscillator osc;
  osc.Init();
  osc.set_shape(argc > 1
      ? static_cast<braids::DigitalOscillatorShape>(std::atoi(argv[1]))
      : braids::OSC_SHAPE_HARMONICS);
  const int settings[][3] = {
    {45*128 + 7, 0, 0}, {69*128, 25971, 16384},
    {105*128 + 1, 31247, 32767}, {116*128 + 13, 17, 8500},
    {92*128 + 59, 10649, 24003}, {58*128, 32767, 32767}
  };
  for (const auto& p : settings) {
    uint32_t hash = 2166136261u;
    for (int frame = 0; frame < 3072; frame += 24) {
      uint8_t sync[24] = {};
      int16_t out[24];
      switch ((frame / 24) % 4) {
        case 0: sync[4] = sync[9] = sync[14] = sync[23] = 1; break;
        case 1: sync[1] = sync[8] = sync[21] = 1; break;
        case 2: sync[22] = 1; break;
      }
      if (argc > 2 && (frame == 48 || frame == 864 || frame == 1776 || frame == 2376)) osc.Strike();
      osc.set_pitch(p[0]);
      osc.set_parameters(p[1], p[2]);
      osc.Render(sync, out, 24);
      for (auto sample : out) hash = (hash ^ uint16_t(sample)) * 16777619u;
    }
    std::printf("%d %08x\n", p[0], unsigned(hash));
  }
}
