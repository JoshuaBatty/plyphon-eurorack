// Render the Clouds stereo WSOLA player over a frozen two-second recording.
// Use the original window.h at 61d7146, which rearms a completed window in Start().
#include <algorithm>
#include <cstdio>
#include <cstring>
#include "clouds/dsp/wsola_sample_player.h"

int main() {
  using namespace clouds;
  constexpr int frames = 64000;
  static int16_t tape[2][frames + kInterpolationTail], tail[2][kCrossFadeSize];
  static AudioBuffer<RESOLUTION_16_BIT> channel[2];
  for (int c = 0; c < 2; ++c) channel[c].Init(tape[c], frames + kInterpolationTail, tail[c]);
  for (int i = 0; i < 65536; ++i) {
    channel[0].Write(((i * 7 + i / 19) % 1021 - 510) / 1024.0f);
    channel[1].Write(((i * 19 + i / 53) % 509 - 254) / 512.0f);
  }
  static uint32_t signs[3 * 130];
  static Correlator search;
  static WSOLASamplePlayer player;
  search.Init(signs, signs + 130);
  player.Init(&search, 2);
  Parameters p = {};
  p.position = 0.0625f;
  p.size = 0.125f;
  for (int i = 0; i < 16384; i += 32) {
    float out[64];
    p.pitch = i < 512 ? 12.f : -5.1234f;
    p.trigger = i == 1024 || i == 1376 || i == 1728;
    player.Play(channel, p, out, 32);
    player.LoadCorrelator(channel);
    while (!search.done()) search.EvaluateNextCandidate();
    if (i % 512 == 0 || i == 992 || i == 1376 || i == 1728) {
      printf("%d %.9g %.9g\n", i + 19, out[38], out[39]);
    }
  }
}
