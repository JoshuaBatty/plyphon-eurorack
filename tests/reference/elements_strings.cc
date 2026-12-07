// Build with -O2 -ffp-contract=off -DTEST and the Eurorack include directory,
// elements/resources.cc, elements/dsp/{part,voice,resonator,string,exciter,tube,
// multistage_envelope,ominous_voice}.cc and stmlib/{utils/random,dsp/units}.cc.
#include <cstdio>
#include "elements/dsp/part.h"
#include "stmlib/utils/random.h"

int main() {
  static elements::Part parts[8];
  static uint16_t memory[32768];
  constexpr int frames=24576;
  static float silence[frames], impulse[frames], main[frames], aux[frames];
  impulse[99]=0.5f;impulse[4097]=-.35f;
  const float space[]={.03f,.48f,.99f,1.8f};
  for (int n=0;n<8;++n) {
    stmlib::Random::Seed(0x21);
    auto& part=parts[n];part.Init(memory);
    part.set_resonator_model(n<4 ? elements::RESONATOR_MODEL_STRING : elements::RESONATOR_MODEL_STRINGS);
    auto p=part.mutable_patch();
    p->exciter_bow_level=p->exciter_blow_level=p->exciter_strike_level=0.f;
    p->resonator_geometry=(n%4)*.29f+.05f;
    p->resonator_damping=.54f;p->resonator_position=.32f;p->resonator_brightness=.62f;
    p->space=space[n%4];
    elements::PerformanceState state={};state.note=57.f;state.strength=.5f;
    for(int i=0;i<frames;i+=16)part.Process(state,silence+i,impulse+i,main+i,aux+i,16);
    std::printf("%d",n);
    for(int i:{99,112,205,317,1541,4191,7209,10523,17231,23909})std::printf(" %.9g %.9g",main[i],aux[i]);
    std::printf("\n");
  }
}
