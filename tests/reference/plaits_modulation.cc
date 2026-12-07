// Compile with -O2 -ffp-contract=off -DTEST, plaits/resources.cc, all plaits/dsp
// .cc sources and stmlib/{dsp/units,utils/random}.cc from the pinned checkout.
#include <cstdio>
#include "plaits/dsp/voice.h"
#include "stmlib/utils/random.h"

int main() {
  constexpr int models[]={21,13,1,7};
  constexpr float depth[][3]={{1.f,0.f,0.f},{-0.64f,0.f,0.f},{0.f,0.8f,0.f},
    {0.f,-1.f,0.f},{0.f,0.f,0.9f},{0.f,0.f,-0.75f},{0.35f,-0.65f,0.5f}};
  static plaits::Voice voices[28];
  alignas(16) static char memory[65536];
  constexpr int frames=3072;
  int row=0;
  for(int engine:models) for(const auto& d:depth) {
    stmlib::Random::Seed(0x21);
    stmlib::BufferAllocator allocator(memory,sizeof(memory));
    auto& voice=voices[row];
    voice.Init(&allocator);
    plaits::Patch p={};
    p.engine=engine;p.note=57.f;p.harmonics=.3f;p.timbre=.47f;p.morph=.58f;
    p.decay=(row%3)*.4f;p.lpg_colour=.65f;
    p.frequency_modulation_amount=d[0];p.timbre_modulation_amount=d[1];p.morph_modulation_amount=d[2];
    plaits::Modulations m={};m.trigger_patched=true;
    plaits::Voice::Frame out[frames];
    for(int i=0;i<frames;i+=12){
      m.trigger=(i>=24&&i<144)||(i>=612&&i<624) ? 1.f : 0.f;
      voice.Render(p,m,out+i,12);
    }
    std::printf("%d",row++);
    for(int i:{71,73,89,147,231,473,659,691,1069,2015,3053})
      std::printf(" %d %d",out[i].out,out[i].aux);
    std::printf("\n");
  }
}
