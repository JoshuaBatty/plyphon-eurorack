// Print reference samples for the six Warps cross-modulation transfer functions.
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>

// Exercise the production kernel between its two sample-rate converters.
#define private public
#include "warps/dsp/modulator.h"
#undef private
#include "warps/dsp/modulator.cc"

int main() {
  using namespace warps;
  constexpr int n = 60;  // Warps processes 60 stereo input frames per block.
  for (int mark = 0; mark <= 10; ++mark) {
    const float position = mark * 0.5f;
    for (float timbre : {0.0f, 0.47f, 1.0f}) {
      Modulator mod;
      SampleRateConverter<SRC_UP, 6, 48> up_m, up_c;
      SampleRateConverter<SRC_DOWN, 6, 48> down;
      up_m.Init();
      up_c.Init();
      down.Init();
      Parameters p = {};
      p.modulation_algorithm = position / 8.0f;
      p.modulation_parameter = timbre;
      const float t = p.skewed_modulation_parameter();
      const int mode = int(position);
      const float balance = position - mode;
      printf("%.1f %.2f", position, timbre);
      for (int block = 0; block < 2; ++block) {
        float m[n], c[n], m_up[6*n], c_up[6*n], wet[6*n], out[n];
        for (int j = 0; j < n; ++j) {
          int i = block * n + j;
          m[j] = ((i * 13 / 5 + i / 17) % 61 - 30) / 32.0f;
          c[j] = ((i * 7 / 4 + i / 11) % 53 - 26) / 32.0f;
        }
        up_m.Process(m, m_up, n);
        up_c.Process(c, c_up, n);
        (mod.*Modulator::xmod_table_[mode])(
            balance, balance, t, t, m_up, c_up, wet, 6*n);
        down.Process(wet, out, 6*n);
        for (int j : {4, 7, 12, 23, 39, 59}) {
          printf(" %.9g", out[j]);
        }
      }
      putchar('\n');
    }
  }
}
