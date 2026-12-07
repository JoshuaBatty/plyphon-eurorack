// Compare the wet signal before reverb and output gain in the upstream block processor.
#include <algorithm>
#include <cstdio>
#include <cstring>
#include <cstdlib>
#define private public
#include "clouds/dsp/granular_processor.h"
#undef private
#include "stmlib/utils/random.h"

int main(int argc, char** argv) {
  if (argc != 3) return 1;
  const int mode = atoi(argv[1]), quality = atoi(argv[2]);
  alignas(float) static uint8_t big[118784], small[65408];
  static clouds::GranularProcessor processor;
  processor.Init(big,sizeof(big),small,sizeof(small));
  processor.set_quality(quality);
  processor.set_playback_mode(static_cast<clouds::PlaybackMode>(mode));
  processor.Prepare();
  stmlib::Random::Seed(0x21);
  auto& p=*processor.mutable_parameters();
  p.position=0.0625f; p.size=0.125f; p.pitch=7.f;
  p.texture=mode==clouds::PLAYBACK_MODE_GRANULAR ? 0.9f : 0.638f;
  p.density=0.13f; p.stereo_spread=0.375f; p.feedback=0.45f;
  for(int i=0; i<96000;i+=32) {
    clouds::ShortFrame in[32],out[32];
    for(int j=0;j<32;++j) {
      int n=i+j;
      in[j].l=((n*7+n/19)%1021-510)*16;
      in[j].r=((n*19+n/53)%509-254)*24;
    }
    p.freeze=i>=65536 && i<73728;
    p.trigger=i%1536==0 && mode==clouds::PLAYBACK_MODE_GRANULAR;
    processor.Process(in,out,32);
    for(int j=0;j<32;++j) if((i+j)%997==21) {
      auto f=processor.fb_[j];
      printf("%d %d %d %.9g %.9g\n",mode==clouds::PLAYBACK_MODE_GRANULAR ? 0 : 1,quality+1,i+j,f.l,f.r);
    }
  }
}
