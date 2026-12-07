// Exercise both lanes of the original excitation processors without board support.
#include <cstdio>
#include "streams/envelope.h"
#include "streams/filter_controller.h"
#include "streams/lorenz_generator.h"
#include "streams/vactrol.h"

static int excitation(int frame, int lane) {
  int shift = (frame + 37 * lane) % 1021;
  if (shift < 141) return 28000;
  if (shift < 153) return -23000;
  if (shift < 447) return (shift - 153) * 98;
  return (frame > 2200 && frame < 2901) ? 30800 : 0;
}

struct Patch {
  int shape_a, amount_a, shape_b, amount_b;
  bool linked;
};

template<class T>
static void render(T& p, int mode, Patch patch, int lane) {
  p.Init();
  int32_t knobs[] = {patch.shape_a, patch.amount_a, patch.shape_b, patch.amount_b};
  p.Configure(mode == 6 || mode == 8, knobs + 2 * lane, patch.linked ? knobs : nullptr);
  printf("%d %d %d %d %d %d %d", mode, patch.shape_a, patch.amount_a,
         patch.shape_b, patch.amount_b, patch.linked, lane);
  const int probes[] = {0,1,7,31,113,139,152,194,385,955,1020,1100,2444,3691,6149,8191};
  int next = 0;
  for (int i = 0; i <= 8191; ++i) {
    uint16_t gain, cutoff;
    p.Process(0, excitation(i, lane), &gain, &cutoff);
    if (i == probes[next]) {
      printf(" %u %u", gain, cutoff);
      ++next;
    }
  }
  putchar('\n');
}

int main() {
  const Patch patches[] = {
    {4096, 8192, 4096, 8192, false}, {42100, 36000, 42100, 36000, false},
    {60000, 65535, 60000, 65535, false}, {0, 0, 65535, 65535, false},
    {65535, 0, 0, 65535, false}, {511, 12000, 54500, 65535, true},
    {65535, 0, 0, 65535, true}, {0, 65535, 65535, 0, true},
  };
  constexpr unsigned count = sizeof(patches) / sizeof(Patch);
  // Each firmware instance starts in zero-initialized static storage.
  static streams::Envelope envelopes[2][count][2];
  static streams::Vactrol vactrols[2][count][2];
  static streams::FilterController filters[count][2];
  static streams::LorenzGenerator lorenz[count][2];
  for (int mode = 5; mode <= 10; ++mode) {
    for (unsigned k = 0; k < count; ++k) {
      const Patch patch = patches[k];
      if (patch.linked && mode > 8) continue;
      for (int lane = 0; lane < 2; ++lane) {
        if (mode <= 6) render(envelopes[mode - 5][k][lane], mode, patch, lane);
        else if (mode <= 8) render(vactrols[mode - 7][k][lane], mode, patch, lane);
        else if (mode == 9) render(filters[k][lane], mode, patch, lane);
        else {
          lorenz[k][lane].set_index(lane);
          render(lorenz[k][lane], mode, patch, lane);
        }
      }
    }
  }
}
