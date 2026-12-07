// Build with the original Elements sources listed in elements_body.cc.
#include <cstdio>
#include "elements/dsp/part.h"
#include "stmlib/utils/random.h"

int main() {
  static elements::Part part;
  static uint16_t memory[32768];
  part.Init(memory);
  stmlib::Random::Seed(0x21);
  auto* p=part.mutable_patch();
  p->exciter_bow_level=.2f; p->exciter_blow_level=.4f; p->exciter_strike_level=.75f;
  p->resonator_damping=.6f; p->resonator_position=.45f; p->space=.65f;
  int voices[]={1,2,3,4,2,4,3,1};
  elements::PerformanceState state={};
  state.strength=.5f;
  for(int n=0; n<8; ++n) {
    int voice=voices[n];
    part.set_easter_egg(voice==4);
    if(voice<4) part.set_resonator_model(static_cast<elements::ResonatorModel>(voice-1));
    state.note=n%2?69.f:57.f;
    p->resonator_geometry=.1f+.1f*n;
    p->resonator_brightness=.8f-.08f*n;
    float strike[512]={}, blow[512]={}, main[512], aux[512];
    strike[53]=-.2f; blow[137]=.18f;
    for(int i=0; i<512; i+=16) {
      state.gate=n%2 ? i<224 || i>=368 : i>=176;
      part.Process(state,blow+i,strike+i,main+i,aux+i,16);
    }
    std::printf("%d",n);
    for(int i: {3,30,80,201,255,389,507}) std::printf(" %.9g %.9g",main[i],aux[i]);
    std::printf("\n");
  }
}
