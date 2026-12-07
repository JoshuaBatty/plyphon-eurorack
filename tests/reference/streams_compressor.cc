// Print the gain DAC codes before channel calibration and the analog VCA.
#include <cstdio>
#include "streams/compressor.h"

int main() {
  const int patches[][3] = {
    {0,16384,16384}, {1,16384,16384}, {0,24576,45056}, {1,24576,45056},
    {0,49152,65535}, {1,49152,65535}, {0,0,32768}
  };
  const int probes[] = {0, 63, 64, 68, 98, 205, 255, 310, 383, 520, 650,
                        690, 800, 1279, 1400, 1500, 1530, 1800, 2200, 2870,
                        4096, 4352, 7200, 8191};
  static streams::Compressor lane[7][2];
  for (int patch = 0; patch < 7; ++patch) {
    int32_t knobs[] = {patches[patch][1], patches[patch][2]};
    for (auto& comp : lane[patch]) {
      comp.Init();
      comp.Configure(patches[patch][0], knobs, nullptr);
    }
    printf("%d %d %d", patches[patch][0] + 3, knobs[0], knobs[1]);
    int next = 0;
    for (int i = 0; i <= 8191; ++i) {
      const int a = i < 64 ? 2048 : i < 1280 ? 24576 : 8192;
      const int b = i < 1024 ? -16384 : -6144;
      const int sa = i >= 256 && i < 384 ? 1025 : i >= 1500 && i < 2200 ? -30720 : 0;
      const int sb = i >= 512 && i < 1024 ? -16000 : i >= 4096 && i < 7168 ? 24576 : 0;
      uint16_t ga, gb, cutoff;
      lane[patch][0].Process(a, sa, &ga, &cutoff);
      lane[patch][1].Process(b, sb, &gb, &cutoff);
      if (i == probes[next]) {
        printf(" %u %u", ga, gb);
        ++next;
      }
    }
    putchar('\n');
  }
}
