// Original stereophonic 4096-point phase vocoder, serviced once per 32 samples.
#include <algorithm>
#include <cstdio>
#include "clouds/dsp/parameters.h"
#include "clouds/dsp/pvoc/phase_vocoder.h"
#include "stmlib/utils/random.h"

int main() {
  const int probes[]={2049,3127,4719,5331,6893,8113,9327,10531,12057,13301,14777,
                      15853,17011,19331,21377,23111,24897,26937,29137,31111};
  for (int patch=0;patch<4;++patch) {
    alignas(float) unsigned char memory[2][65408]={};
    void* buffers[]={memory[0],memory[1]};
    size_t sizes[]={65408,65408};
    clouds::PhaseVocoder v;
    stmlib::Random::Seed(0x21);
    v.Init(buffers,sizes,clouds::lut_sine_window_4096,4096,2,16,32000);
    clouds::Parameters p={};
    const float size[]={0.5f,0.35f,0.8f,0.68f};
    const float density[]={0.5f,0.3f,0.85f,0.2f};
    const float pitch[]={0.f,-5.125f,7.f,12.f};
    const float texture[]={0.5f,0.22f,0.76f,0.52f};
    p.position=0.375f;
    p.pitch=pitch[patch];
    p.spectral.quantization=texture[patch];
    p.spectral.refresh_rate=0.01f+0.99f*density[patch];
    float w=size[patch]-0.5f;
    p.spectral.warp=4.f*w*w*w+0.5f;
    float d=density[patch]-0.5f;
    p.spectral.phase_randomization=std::max(0.f,std::min(1.f,d*(d*4.2f)-0.05f));
    printf("%.9g %.9g %.9g %.9g",size[patch],density[patch]*80.f,p.pitch,texture[patch]);
    int probe=0;
    for (int i=0;i<32768;i+=32) {
      clouds::FloatFrame in[32],out[32];
      for (int j=0;j<32;++j) {
        int n=i+j;
        in[j].l=n<16384 ? ((n*7+n/19)%1021-510)/2048.f:0.f;
        in[j].r=n<16384 ? ((n*19+n/53)%509-254)/1024.f:0.f;
      }
      p.freeze=i>=16384;
      p.gate=(patch==2 && i>=20480 && i<24576) || (patch==3 && (i/1024)%2==1);
      v.Process(p,in,out,32);
      v.Buffer();
      for(int j=0;j<32 && probe<int(sizeof(probes)/sizeof(probes[0]));++j) {
        if(i+j==probes[probe]){printf(" %.9g %.9g",out[j].l,out[j].r);++probe;}
      }
    }
    putchar('\n');
  }
}
