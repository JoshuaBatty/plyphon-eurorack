// Compile with -std=c++17 -O2 -DTEST -fwrapv and tides/resources.cc.
#include <algorithm>
#include <cmath>
#include <cstdio>
#define private public
#include "tides/generator.h"
#undef private
#include "tides/resources.h"
namespace tides { static uint32_t guarded[LUT_CUTOFF_SIZE+1]; }
#define lut_cutoff guarded
#include "tides/generator.cc"
#undef lut_cutoff

int main() {
  std::copy_n(tides::lut_cutoff,LUT_CUTOFF_SIZE,tides::guarded);
  tides::guarded[LUT_CUTOFF_SIZE]=tides::lut_cutoff[LUT_CUTOFF_SIZE-1];
  for (int audio : {0,1}) for (int mode : {1,2,3}) for(int ratio : {0,-3,5}) for(int k : {0,1}) {
    // Upstream initializes a static generator; its constructor leaves fields untouched.
    static tides::Generator generators[36];
    static int index=0;
    auto& gen=generators[index++];
    gen.Init();
    gen.set_range(audio ? tides::GENERATOR_RANGE_HIGH : tides::GENERATOR_RANGE_MEDIUM);
    gen.set_mode(mode==1?tides::GENERATOR_MODE_AD:mode==2?tides::GENERATOR_MODE_LOOPING:tides::GENERATOR_MODE_AR);
    gen.pitch_=48*128;
    gen.set_sync(ratio!=0);
    gen.set_frequency_ratio(ratio<0?tides::FrequencyRatio{2,3}:tides::FrequencyRatio{2,1});
    gen.set_shape(k?16384:-16384);
    gen.set_slope(k?-20480:12288);
    gen.set_smoothness(k?24576:-20480);
    bool gate=false,clk=false;
    unsigned long long hash=14695981039346656037ull;
    for(int n=0;n<32768;n+=16) {
      uint8_t flags[16]{};
      for(int j=0;j<16;++j) {
        int t=n+j, period=t<8192?293:t<16384?731:463;
        bool g=t%4801>475 && t%4801<4011;
        bool c=t%period>period/2;
        flags[j]=(g?tides::CONTROL_GATE:0)|(g&&!gate?tides::CONTROL_GATE_RISING:0)|(c&&!clk?tides::CONTROL_CLOCK_RISING:0);
        gate=g; clk=c;
      }
      tides::GeneratorSample out[16];
      if(audio) gen.ProcessAudioRate(flags,out,16);
      else gen.ProcessControlRate(flags,out,16);
      gen.ProcessFilterWavefolder(out,16);
      for(auto& s:out) for(unsigned w:{unsigned(s.unipolar),unsigned(uint16_t(s.bipolar)),unsigned(s.flags&1),unsigned((s.flags>>1)&1)}) {
        hash=(hash^w)*1099511628211ull;
      }
    }
    std::printf("%d %d %d %d %016llx\n",audio,mode,ratio,k,hash);
  }
}
