// Run the original factory synth with no grain triggers and a fixed bank.
#include <cstdio>
#include "beads/dsp/synth.h"

int main() {
  const int probes[] = {0,1,11,27,143,598,600,703,1199,1535,2191,4093,6973,12023};
  for (int patch = 0; patch < 4; ++patch) {
    beads::Synth synth;
    uint16_t memory[32768];
    synth.Init(memory);
    beads::ModulatedParameter density = {0.5f,0.f};
    beads::Parameters p = {};
    p.time.base = 0.37f;
    p.time.attenuverter = 0.7f;
    p.pitch.base = -7.125f;
    beads::Processor::MixParameters mix = {};
    mix.feedback = patch == 0 ? 0.f : 1.f;
    mix.dry_wet = 0.25f;
    mix.reverb_amount = patch % 2 ? 0.9f : 0.f;
    bool frozen[12] = {};
    stmlib::GateFlags gates[12] = {};
    size_t probe = 0;
    printf("%d", patch);
    for (int i = 0; i < 12024; i += 12) {
      beads::FloatFrame out[12];
      synth.Render(beads::SEED_BUTTON_STATE_OFF,gates,frozen,
          static_cast<beads::Synth::Resolution>(patch),density,p,mix,out,12);
      for (int j = 0; j < 12 && probe < sizeof(probes)/sizeof(probes[0]); ++j) {
        if (i + j == probes[probe]) {
          printf(" %.9g %.9g", out[j].l,out[j].r);
          ++probe;
        }
      }
    }
    putchar('\n');
  }
}
