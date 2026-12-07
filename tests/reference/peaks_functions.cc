// Build with -std=c++17 -O2 -DTEST -fwrapv, both pulse processor .cc files,
// peaks/resources.cc, stmlib/utils/random.cc, and the pinned Eurorack include path.
#include <algorithm>
#include <cstdint>
#include <type_traits>
#include "peaks/number_station/number_station.h"
#include <cstdio>
#include "peaks/modulations/bouncing_ball.h"
#include "peaks/modulations/multistage_envelope.h"
#include "peaks/modulations/lfo.h"
#include "peaks/modulations/mini_sequencer.h"
#include "peaks/pulse_processor/pulse_shaper.h"
#include "peaks/pulse_processor/pulse_randomizer.h"
#include "stmlib/utils/random.h"

template<typename Processor>
void reference(int mode, int lane, uint16_t* p) {
  static Processor instances[24];
  static int instance;
  Processor& dsp=instances[instance++];
  stmlib::Random::Seed(33+lane);
  dsp.Init();
  if constexpr (std::is_same_v<Processor,peaks::NumberStation>) dsp.set_voice(mode==16);
  if constexpr (std::is_same_v<Processor,peaks::Lfo>) dsp.set_sync(mode==14);
  dsp.Configure(p,peaks::CONTROL_MODE_FULL);
  uint64_t hash=14695981039346656037ull;
  const int edges[][8]={{0,128,244,816,852,2200,6204,8252},{4,72,276,804,912,2300,4812,8012}};
  peaks::GateFlags old=0;
  int16_t history[3]={};
  for(int frame=0;frame<16384;frame+=4) {
    peaks::GateFlags flags[4]={};
    for(int j=0;j<4;++j){
      const auto high=[&](int ch) {
        for (int edge:edges[ch]) if(frame+j>=edge && frame+j<edge+3) return true;
        return false;
      };
      auto gate=peaks::ExtractGateFlags(old,high(lane));
      auto aux=lane==0?peaks::ExtractGateFlags(old>>4,high(1)):0;
      old=flags[j]=gate | (aux<<4);
    }
    int16_t out[4];
    dsp.Process(flags,out,4);
    for (int16_t value:out) {
      if constexpr (std::is_same_v<Processor,peaks::NumberStation>) {
        auto native=value;
        value=history[0];
        history[0]=history[1]; history[1]=history[2]; history[2]=native;
      }
      hash=(hash^uint16_t(value))*1099511628211ull;
    }
  }
  std::printf("%d %d %u %u %u %u %016llx\n",mode,lane,p[0],p[1],p[2],p[3],(unsigned long long)hash);
}

int main(){
  uint16_t settings[][4]={{65535,44001,2500,48119},{3571,57825,13600,60115},{0,65535,0,65535}};
  for(auto& p:settings) for(int ch=0;ch<2;++ch){
    reference<peaks::PulseShaper>(8,ch,p);
    reference<peaks::PulseRandomizer>(9,ch,p);
    reference<peaks::BouncingBall>(10,ch,p);
    reference<peaks::MiniSequencer>(11,ch,p);
    reference<peaks::NumberStation>(15,ch,p);
    reference<peaks::NumberStation>(16,ch,p);
    reference<peaks::MultistageEnvelope>(12,ch,p);
    reference<peaks::Lfo>(13,ch,p);
    reference<peaks::Lfo>(14,ch,p);
  }
  uint16_t more[][4]={{49152,1000,60000,0},{55000,24000,30000,40000},{56000,34500,10000,48000}};
  for(auto& p:more) for(int ch=0;ch<2;++ch) {
    reference<peaks::Lfo>(13,ch,p);
    reference<peaks::Lfo>(14,ch,p);
  }
}
