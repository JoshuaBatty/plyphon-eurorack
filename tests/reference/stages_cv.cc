// Compile with -DTEST -O2 -ffp-contract=off and the pinned sources:
// stages/{segment_generator,resources}.cc, tides2/ramp/ramp_extractor.cc,
// stmlib/dsp/units.cc and stmlib/utils/random.cc.
#include <cmath>
#include <cstdio>
#include "stages/segment_generator.h"
int main() {
  for (int function : {1, 2, 3}) for (float response : {0.f, .375f, .75f}) {
    static stages::SegmentGenerator storage[9]{};
    static int which = 0;
    auto& g = storage[which++];
    g.Init();
    g.ConfigureSingleSegment(function == 2,
      {function == 3 ? stages::segment::TYPE_HOLD : stages::segment::TYPE_STEP, false});
    unsigned long long hash = 14695981039346656037ull;
    bool previous = false;
    for (int n = 0; n < 65536; n += 8) {
      g.set_segment_parameters(0, ((n / 8 * 37) % 127 - 64) / 64.f, response);
      stmlib::GateFlags gate[8];
      for (int j = 0; j < 8; ++j) {
        bool high = (n + j) % 991 >= 733;
        gate[j] = stmlib::ExtractGateFlags(previous ? stmlib::GATE_FLAG_HIGH : 0, high);
        previous = high;
      }
      stages::SegmentGenerator::Output out[8];
      g.Process(gate, out, 8);
      for (auto& s : out) {
        unsigned word = unsigned(int(std::round(s.value * 32768.f))) & 65535;
        hash = (hash ^ word) * 1099511628211ull;
        hash = (hash ^ (s.segment == 0)) * 1099511628211ull;
      }
    }
    std::printf("%d %.3f %016llx\n", function, response, hash);
  }
}
