// Build with -DTEST -O2 -fwrapv -I. and braids/{resources,macro_oscillator,
// digital_oscillator,analog_oscillator,quantizer}.cc and stmlib/utils/random.cc.
// This driver uses the original signal classes and the output loop from RenderBlock.
#include <cstdio>
#include <algorithm>
#include "braids/envelope.h"
#include "braids/macro_oscillator.h"
#include "braids/quantizer_scales.h"
#include "braids/signature_waveshaper.h"
#include "braids/vco_jitter_source.h"
using namespace braids;
struct Voice {
  Envelope ad; MacroOscillator osc; Quantizer q;
  SignatureWaveshaper ws; VcoJitterSource jitter;
};
int main() {
  constexpr MacroOscillatorShape shape[] = {MACRO_OSC_SHAPE_WAVETABLES, MACRO_OSC_SHAPE_WAVE_MAP,
    MACRO_OSC_SHAPE_FM, MACRO_OSC_SHAPE_HARMONICS, MACRO_OSC_SHAPE_CSAW, MACRO_OSC_SHAPE_DIGITAL_FILTER_LP};
  constexpr int factors[] = {24,12,6,4,3,2,1};
  constexpr int masks[] = {0xc000,0xe000,0xf000,0xf800,0xff00,0xfff0,0xffff};
  static Voice voices[7];
  for (int m=0; m<7; ++m) {
    auto& v=voices[m];
    v.ad.Init(); v.osc.Init(); v.q.Init(); v.jitter.Init();
    v.osc.set_shape(shape[m == 6 ? 4 : m]); stmlib::Random::Seed(0x21);
    int gain=0;
    for(int row=0; row<(m==6 ? 1 : 7); ++row) {
      bool drift_test=m==6;
      int scale=drift_test ? 0 : (row*8);
      int root=(60+row%12)*128;
      int attack=row==6 ? 15 : row%3, decay=row==0 ? 15 : (6-row);
      int pitch_depth=drift_test || row==3 ? 0 : (row%2 ? 15:0);
      int timbre_depth=drift_test || row==3 ? 0 : (row%3==1 ? 0:row*2);
      int color_depth=drift_test ? 0 : (row%2 ? 0:15);
      bool vca=!drift_test && row!=3;
      int signature=drift_test ? 0:row%5;
      v.q.Configure(scales[scale]);
      v.ws.Init(row==0 ? 0x21c4 : row*2730);
      unsigned hash=2166136261u;
      int frames=drift_test ? 24*90000 : 3072;
      for (int i=0;i<frames;i+=24) {
        v.ad.Update(attack*8,decay*8);
        int ad=v.ad.Render();
        int pitch=v.q.Process(45*128+row*237+53,root)+v.jitter.Render(4)+(ad*pitch_depth>>7);
        int t=std::min(32767,5300 + row*3100 + (ad*timbre_depth >> 5));
        int c=std::min(32767,2800 + row*4000 + (ad*color_depth >> 5));
        v.osc.set_pitch(std::min(16383,std::max(0,pitch)));
        v.osc.set_parameters(t,c);
        if (i==48 || i==1008 || i==2016) {v.osc.Strike();v.ad.Trigger(ENV_SEGMENT_ATTACK);}
        uint8_t sync[24]={}; int16_t out[24];
        if (!drift_test && !vca && !pitch_depth && !timbre_depth && !color_depth) sync[5] = 1;
        v.osc.Render(sync,out,24);
        int held=0;
        for(int j=0;j<24;++j) {
          if (j%factors[drift_test?6:row]==0) held=int16_t(out[j]&masks[drift_test?6:6-row]);
          int16_t sample=held*gain>>16;
          gain+=((vca?ad:65535)-gain)>>4;
          int y=stmlib::Mix(sample,(int16_t)v.ws.Transform(sample),signature*signature*4095);
          hash=(hash^uint16_t(y))*16777619u;
        }
      }
      std::printf("%d %d %08x\n",m,row,hash);
    }
  }
}
