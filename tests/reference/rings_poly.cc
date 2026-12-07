// Build like rings_fm.cc. Prints both pickups as notes ring across eight strums.
#include <cstdio>
#include "rings/dsp/part.h"
#include "stmlib/utils/random.h"

int main() {
  static rings::Part parts[6][3][2];
  static uint16_t reverb[32768];
  const rings::ResonatorModel models[] = {rings::RESONATOR_MODEL_MODAL,
    rings::RESONATOR_MODEL_STRING, rings::RESONATOR_MODEL_SYMPATHETIC_STRING,
    rings::RESONATOR_MODEL_SYMPATHETIC_STRING_QUANTIZED,
    rings::RESONATOR_MODEL_FM_VOICE, rings::RESONATOR_MODEL_STRING_AND_REVERB};
  constexpr int frames=3840;
  float input[frames], out[frames], aux[frames];
  const int notes[] = {0,7,3,12,-5,2,9,0};
  for (int model=0;model<6;++model) for (int voices=2;voices<=4;++voices) for (int internal=0;internal<=1;++internal) {
    auto& part=parts[model][voices-2][internal];
    part.Init(reverb);part.set_model(models[model]);part.set_polyphony(voices);
    stmlib::Random::Seed(0x21);
    rings::PerformanceState p = {};
    p.tonic=57.f; p.internal_exciter=internal; p.chord=internal ? 8 : 3;
    rings::Patch patch = {};
    patch.structure=internal ? .81f : .33f;
    patch.brightness=.58f;patch.damping=.53f;patch.position=.29f;
    for (int i=0; i<frames; i+=24) {
      p.note=notes[(i/384)%8];p.strum=i%384==96;
      for (int j=0;j<24;++j) input[i+j]=!internal && p.strum && j==5 ? .5f : 0.f;
      part.Process(p,patch,input+i,out+i,aux+i,24);
    }
    std::printf("%d %d %d",model,voices,internal);
    for (int i : {112,285,519,915,1441,1847,2297,2671,3019,3647})
      std::printf(" %.9g %.9g",out[i],aux[i]);
    std::printf("\n");
  }
}
