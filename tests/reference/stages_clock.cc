// Use the same upstream source files and compiler flags as stages_cv.cc.
#include <cmath>
#include <cstdio>
#include "stages/segment_generator.h"
int main() {
  for (int mode : {4, 5}) for (float knob : {0.f,.5f,1.f}) for (float shape : {.125f,.5f,.875f}) {
    static stages::SegmentGenerator storage[18]{};
    static int which = 0;
    auto& g = storage[which++];
    g.Init();
    stages::segment::Configuration config{mode == 4 ? stages::segment::TYPE_RAMP : stages::segment::TYPE_ALT,true};
    g.Configure(true,&config,1);
    g.set_segment_parameters(0,knob,shape);
    unsigned long long hash = 14695981039346656037ull;
    bool previous = false;
    for (int n=0;n<32768;n+=8) {
      stmlib::GateFlags gate[8];
      for (int i=0;i<8;++i) {
        int t=n+i, period=t<8192?389:t<16384?71:179;
        bool high=t%period>=period*2/3;
        gate[i]=stmlib::ExtractGateFlags(previous?stmlib::GATE_FLAG_HIGH:0,high);
        previous=high;
      }
      stages::SegmentGenerator::Output out[8];
      g.Process(gate,out,8);
      for (auto& s:out) {
        unsigned word=unsigned(int(std::round(s.value*32768.f)))&65535;
        hash=(hash^word)*1099511628211ull;
        hash=(hash^(s.segment==0))*1099511628211ull;
      }
    }
    std::printf("%d %.2f %.3f %016llx\n",mode,knob,shape,hash);
  }
}
