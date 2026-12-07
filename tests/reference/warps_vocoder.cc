// Drive the original 20-band processor at its native rate and block size.
#include <cstdio>
#include "warps/dsp/vocoder.h"
int main() {
  const int probes[] = {61,127,347,559,811,1207,2197,3187,4201,5103,6721,8103,9781,12007,14393};
  const float shifts[] = {0.f,0.5f,1.f,0.22f};
  const float releases[] = {0.f,0.3f,0.6f,0.8f};
  for (int mode = 0; mode < 4; ++mode) {
    warps::Vocoder v;
    v.Init(96000.f);
    v.set_formant_shift(shifts[mode]);
    v.set_release_time(releases[mode]*(2.f-releases[mode]));
    printf("%.9g %.9g",shifts[mode],releases[mode]);
    size_t probe = 0;
    for (int i=0; i<14400; i+=60) {
      float m[60],c[60],out[60];
      for (int j=0;j<60;++j) {
        int n=i+j;
        c[j]=((n*43)%257-128)/128.f;
        m[j]=n<4800 ? ((n%97)<43 ? 0.75f:-0.375f) : (n<9600 ? ((n%11)<3 ? 0.5f:-0.625f) : 0.f);
      }
      if (mode==3 && i==4800) v.set_release_time(1.f);
      v.Process(m,c,out,60);
      for (int j=0;j<60 && probe<sizeof(probes)/sizeof(probes[0]);++j) {
        if (i+j==probes[probe]) {printf(" %.9g",out[j]); ++probe;}
      }
    }
    putchar('\n');
  }
}
