// Print selected stereo outputs of the original Clouds looping sample player.
#include <algorithm>
#include <cstdio>
#include <cstring>
#include "clouds/dsp/looping_sample_player.h"

int main() {
  using namespace clouds;
  constexpr int frames = 64000, freeze = 65536, thaw = freeze + 2048;
  static int16_t tape[2][frames + kInterpolationTail], tail[2][kCrossFadeSize];
  static AudioBuffer<RESOLUTION_16_BIT> channel[2];
  static LoopingSamplePlayer player;
  for (int c = 0; c < 2; ++c) channel[c].Init(tape[c], frames + kInterpolationTail, tail[c]);
  player.Init(2);
  Parameters p = {};
  p.position = 0.0625f;
  p.size = 0.125f;
  p.pitch = 12.0f;
  int probes[] = {
      0, 1, 2, 3, 37, 93, 509, 4096, 31999, 63999, 64000, 65535,
      65536, 65537, 65552, 65567, 65568, 65600, 65916, 65917, 65918,
      65919, 65920, 65934, 65949, 65950, 66048, 66071, 66133, 66271,
      66300, 66558, 66559, 66560, 66561,
      66600, 66908, 66909, 66910, 67000, 67257, 67258, 67259, 67583,
      67584, 67585, 67600, 67999
  };
  size_t next = 0;
  for (int i = 0; i <= probes[sizeof(probes) / sizeof(*probes) - 1]; ++i) {
    p.freeze = i >= freeze && i < thaw;
    if (i == freeze + 512) p.pitch = -5.1234f;
    p.trigger = i == freeze + 1024 || i == freeze + 1373 || i == freeze + 1722;
    if (!p.freeze) {
      channel[0].Write(((i * 7 + i / 19) % 1021 - 510) / 1024.0f);
      channel[1].Write(((i * 19 + i / 53) % 509 - 254) / 512.0f);
    }
    float out[2];
    player.Play(channel, p, out, 1);
    if (i == probes[next]) {
      printf("%d %.9g %.9g\n", i, out[0], out[1]);
      ++next;
    }
  }
}
