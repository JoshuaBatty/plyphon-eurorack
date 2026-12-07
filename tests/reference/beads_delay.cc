// Capture original live echoes, frozen slices and transposed taps at each native clock.
#include <cstdio>
#include "beads/dsp/processor.h"

int main() {
  static beads::Processor engines[4];
  alignas(float) static uint8_t banks[3][262144];
  uint8_t* mem[]={banks[0],banks[1],banks[2]};
  static uint16_t room[32768];
  const int media[]={3,2,1,0};
  const int rates[]={48000,32000,48000,24000};
  for(int patch=0;patch<4;++patch) {
    auto& engine=engines[patch];
    engine.Init(mem,room);engine.Configure(static_cast<beads::Processor::Media>(media[patch]),patch==2);
    stmlib::Random::Seed(0x21);
    const int sr=rates[patch];
    const bool free=patch%2!=0;
    beads::Parameters p={};
    p.size.base=1.f;
    p.size.attenuverter=patch<2 ? -0.4f : 0.64f;
    p.pitch.base=patch==0 ? 0.f : 5.125f;
    p.time.base=0.18f;
    p.shape.base=patch%2 ? 0.61f : 0.14f;
    beads::ModulatedParameter density={patch%2 ? 0.32f : 0.68f,0.f};
    beads::Processor::MixParameters mix={0.f,0.f,0.21f,false};
    bool prev=false;
    for(int base=0;base<sr*4;base+=12) {
      if(base>=(2*sr+95)/96*96) {mix.dry_wet=0.9f;mix.feedback=0.65f;}
      beads::FloatFrame in[12],out[12];stmlib::GateFlags gate[12];bool freeze[12];
      for(int j=0;j<12;++j) {
        int n=base+j;
        in[j].l=((n*7+n/19)%1021-510)/2048.f;
        in[j].r=((n*19+n/53)%509-254)/1024.f;
        bool high=n>=sr*2 && n%(n<sr*3 ? 1777 : 2221)<7;
        gate[j]=stmlib::ExtractGateFlags(prev ? stmlib::GATE_FLAG_HIGH : 0,high);
        prev=high;
        freeze[j]=n>=sr*3 && n<(sr*3+3456);
      }
      bool free_clock=free && base>=(7*sr/4+95)/96*96;
      engine.Process(free_clock ? beads::SEED_BUTTON_STATE_LOCKED : beads::SEED_BUTTON_STATE_OFF,
                     free_clock ? nullptr : gate,freeze,density,p,mix,in,out,12);
      for(int j=0;j<12;++j) if(base+j>=2*sr && (base+j)%877==41)
        fprintf(stderr,"%d %d %.9g %.9g\n",patch,base+j,out[j].l,out[j].r);
    }
  }
}
