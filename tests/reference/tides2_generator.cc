// Compile with -std=c++17 -DTEST -O2 -ffp-contract=off and tides2 sources:
// poly_slope_generator.cc, resources.cc and ramp/ramp_extractor.cc.
#include <algorithm>
#include <cmath>
#include <cstdio>
#include "tides2/poly_slope_generator.h"
#include "tides2/ramp/ramp_extractor.h"
int main() {
  for (int mode=0;mode<3;++mode) for (int out=0;out<4;++out)
  for (int audio=0;audio<2;++audio) for(int clock=0;clock<3;++clock) {
    tides::PolySlopeGenerator gen; gen.Init();
    static tides::RampExtractor extractors[72];
    static int patch=0;
    auto& ext=extractors[patch++]; ext.Init(48000.f,40.f/48000.f);
    stmlib::GateFlags previous=0,prev_clock=0;
    unsigned long long hash=14695981039346656037ull;
    for(int n=0;n<8192;n+=8) {
      stmlib::GateFlags gates[8],clocks[8];
      float ramp[8];
      for(int i=0;i<8;++i) {
        int t=n+i,period=t<4096?311:137;
        previous=stmlib::ExtractGateFlags(previous,t%1729>225 && t%1729<1241);
        prev_clock=stmlib::ExtractGateFlags(prev_clock,t%period>period/3);
        gates[i]=clock==1?0:previous; clocks[i]=prev_clock;
      }
      float f=clock?ext.Process(audio,audio && mode==2,{0.75f,4},clocks,ramp,8):317.25f/48000.f;
      tides::PolySlopeGenerator::OutputSample samples[8];
      gen.Render(tides::RampMode(mode),tides::OutputMode(out),tides::Range(audio),f,
        .3125f,.6875f,clock==0?.9375f:clock==1?.3125f:.5f,.8125f,gates,clock==1?ramp:nullptr,samples,8);
      for(auto& s:samples) for(auto x:s.channel) hash=(hash^unsigned(int(std::round(x*4096.f))))*1099511628211ull;
    }
    std::printf("%d %d %d %d %016llx\n",mode,out,audio,clock,hash);
  }
}
