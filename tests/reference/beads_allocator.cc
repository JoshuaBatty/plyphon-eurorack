// Run the unmodified factory synth and print the controls in patch units.
#include <cstdio>
#include "beads/dsp/synth.h"

int main() {
  const int probes[] = {8,19,117,379,1001,2241,3489,4907,6179,8181,8249,
                        10579,11357,12241,14533,17117,20479,24173,28567,31711};
  for (int patch=0;patch<7;++patch) {
    const int modes[]={1,1,2,3,4,4,1};
    const float densities[]={0.5f,0.5f,0.0625f,0.9375f,0.10f,0.88f,0.5f};
    const float d=densities[patch];
    const float hz=patch==2 ? ((130.81278f/48000.f)*stmlib::SemitonesToRatio(-d*192.f))*48000.f :
          patch==3 ? ((0.5f*(130.81278f/48000.f))*stmlib::SemitonesToRatio(-(1.f-d)*192.f))*48000.f:0.f;
    beads::Parameters p={};
    p.size.base=0.82f;
    p.shape.base=0.61f;
    p.time.base=0.28f;
    p.time.attenuverter=patch==2 ? 0.2f:0.f;
    p.pitch.base=3.125f;
    p.monophonic_mode=patch==1;
    if(patch==6) { p.shape.base=0.f; p.time.base=0.f; p.pitch.base=0.f; }
    beads::WavetableGranularPlayer durations;
    durations.Init(48000);
    auto duration=durations.ComputeGrainDuration(p.size.base)/48000.f;
    beads::Synth synth;
    uint16_t memory[32768];
    synth.Init(memory);
    stmlib::Random::Seed(0x21);
    beads::ModulatedParameter density={d,0.f};
    beads::Processor::MixParameters mix={0.f,patch==2 ? 1.f : 0.65f,0.31f,false};
    fprintf(stderr,"%d %.9g %.9g %.9g %.9g",modes[patch],duration,hz,d,p.time.attenuverter);
    size_t probe=0;
    bool last=false;
    for(int i=0;i<32772;i+=12) {
      stmlib::GateFlags g[12];
      bool freeze[12];
      for(int j=0;j<12;++j) {
        int n=i+j;
        bool high=(patch==2 || patch==3) ? n>=7 && n<27500 :
            n>=7 && (n<16384 ? (n-7)%101<4 : (n-16384)%1317<17);
        if(patch==6) high=n>=7 && (n-7)%367<5;
        g[j]=stmlib::ExtractGateFlags(last ? stmlib::GATE_FLAG_HIGH:0,high);
        last=high;
        freeze[j]=n>=8192 && n<11264;
      }
      beads::FloatFrame out[12];
      synth.Render(modes[patch]==4 ? beads::SEED_BUTTON_STATE_LOCKED:beads::SEED_BUTTON_STATE_OFF,
                   g,freeze,beads::Synth::RESOLUTION_16_BIT,density,p,mix,out,12);
      for(int j=0;j<12 && probe<sizeof(probes)/sizeof(probes[0]);++j) {
        if(i+j==probes[probe]) {
          fprintf(stderr," %.9g %.9g",out[j].l,out[j].r);++probe;
        }
      }
    }
    fputc('\n',stderr);
  }
}
