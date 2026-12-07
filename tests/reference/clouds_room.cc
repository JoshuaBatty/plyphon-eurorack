// Stereo tape read through the original modulated 12-bit delay network.
#include <algorithm>
#include <cstdio>
#include "clouds/dsp/looping_sample_player.h"
#include "clouds/dsp/fx/reverb.h"

int main() {
  using namespace clouds;
  static Reverb room;
  static uint16_t memory[16384];
  static int16_t tape[2][64000 + kInterpolationTail], tail[2][kCrossFadeSize];
  static AudioBuffer<RESOLUTION_16_BIT> channel[2];
  static LoopingSamplePlayer player;
  for (int c = 0; c < 2; ++c)
    channel[c].Init(tape[c], 64000 + kInterpolationTail, tail[c]);
  player.Init(2);
  Parameters p = {};
  room.Init(memory);
  float amount = 0.85f * 0.95f;
  room.set_amount(amount * 0.54f);
  room.set_diffusion(0.7f);
  room.set_time(0.35f + 0.63f * amount);
  room.set_input_gain(0.2f);
  room.set_lp(0.6f);
  for (int i = 0; i < 32000; ++i) {
    channel[0].Write(i < 6000 ? ((i * 7 + i / 19) % 1021 - 510) / 1024.0f : 0.0f);
    channel[1].Write(i < 6000 ? ((i * 19 + i / 53) % 509 - 254) / 512.0f : 0.0f);
    float wet[2];
    player.Play(channel, p, wet, 1);
    FloatFrame frame = {wet[0], wet[1]};
    room.Process(&frame, 1);
    if (i % 463 == 13) printf("%d %.9g %.9g\n", i, frame.l, frame.r);
  }
}
