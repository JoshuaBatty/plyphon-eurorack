// Feed the original Beads recording processor at each medium's native output clock.
#include <cstdio>
#include "beads/dsp/processor.h"

int main() {
  static beads::Processor processors[8];
  alignas(float) static uint8_t banks[3][262144];
  uint8_t* memory[]={banks[0],banks[1],banks[2]};
  static uint16_t room[32768];
  for(int patch=0;patch<8;++patch) {
    auto& engine=processors[patch];
    int quality=patch%4+1;
    engine.Init(memory,room);
    engine.Configure(static_cast<beads::Processor::Media>(4-quality),patch>=4);
    beads::Parameters p={};
    p.time.base=0.005f;
    p.size.base=patch%2 ? 0.28f : 0.7f;
    p.pitch.base=3.125f;
    p.shape.base=0.57f;
    stmlib::Random::Seed(0x21);
    beads::ModulatedParameter density={0.5f,0.f};
    beads::Processor::MixParameters mix={0.84f,0.77f,0.31f,false};
    bool previous=false;
    for(int base=0;base<36000;base+=12) {
      beads::FloatFrame in[12],out[12];bool hold[12];stmlib::GateFlags flags[12];
      for(int j=0;j<12;++j){
        int n=base+j;
        in[j].l=((n*7+n/19)%1021-510)/1024.f;
        in[j].r=((n*19+n/53)%509-254)/512.f;
        bool high=n>=7 && (n-7)%373<4;
        flags[j]=stmlib::ExtractGateFlags(previous?stmlib::GATE_FLAG_HIGH:0,high);
        previous=high;hold[j]=n>=18432 && n<21504;
      }
      engine.Process(beads::SEED_BUTTON_STATE_OFF,flags,hold,density,p,mix,in,out,12);
      for(int j=0;j<12;++j) if((base+j)%431==20)
        fprintf(stderr,"%d %d %.9g %.9g\n",patch,base+j,out[j].l,out[j].r);
    }
  }
}
