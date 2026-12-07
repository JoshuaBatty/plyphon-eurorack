// Exercise both original outputs through carrier changes and algorithm morphs.
#include <algorithm>
#include <cstdio>
#include "warps/dsp/modulator.h"
#include "stmlib/utils/random.h"

int main() {
  constexpr float positions[] = {0.f, 1.4f, 2.5f, 3.3f, 4.7f, 5.45f, 5.58f, 5.65f, 6.8f, 8.f};
  static warps::Modulator engines[10];
  for(int patch=0;patch<10;++patch) {
    auto& engine=engines[patch];
    engine.Init(96000);
    stmlib::Random::Seed(0x21);
    auto& p=*engine.mutable_parameters();
    p.carrier_shape=patch%4;
    p.channel_drive[0]=0.73f;
    p.channel_drive[1]=0.81f;
    p.note=57;
    p.modulation_parameter=0.64f;
    p.modulation_algorithm=positions[patch]/8;
    for(int i=0;i<7680;i+=60) {
      if(i==3840) {
        p.modulation_algorithm=positions[(patch+3)%10]/8;
        p.modulation_parameter=0.23f;
        p.channel_drive[1]=0.57f;
        p.carrier_shape=(patch+1)%4;
        p.note=69;
      }
      warps::ShortFrame in[60],out[60];
      for(int j=0;j<60;++j){
        int n=i+j;
        in[j].l=(n*1237+n/7)%32749-16374;
        in[j].r=(n*877+n/19)%28672-14336;
      }
      engine.Process(in,out,60);
      for(int j=0;j<60;++j) if((i+j)%137==0 || (i==3840 && j<8))
        printf("%d %d %d %d\n",patch,i+j,out[j].l,out[j].r);
    }
  }
}
