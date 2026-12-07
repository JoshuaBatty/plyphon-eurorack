// Run the original oscillator against the same note, mode and gate settings as tests/it/yarns.rs.
// From the pinned source directory, compile with -DTEST -I., yarns/{voice,resources}.cc
// and stmlib/utils/random.cc.
#include <cstdio>
#include <initializer_list>
#include "yarns/voice.h"

int main() {
  for (int note : {36*128, 69*128+7, 113*128+15, 127*128}) {
    for (int mode = 1; mode <= 10; ++mode) {
      yarns::Oscillator voice;
      voice.Init(25665, 39187);  // Default five-octave span and zero DAC code.
      uint32_t hash = 2166136261u;
      for (int frame = 0; frame < 4096; frame += 64) {
        bool gate = frame >= 64 && (frame < 1408 || frame >= 2048);
        voice.Render(mode > 5 ? 0x80 | (mode - 5) : mode, note, gate);
        for (int i = 0; i < 64; ++i) hash = (hash ^ voice.ReadSample()) * 16777619u;
      }
      printf("%d %d %08x\n", note, mode, unsigned(hash));
    }
  }
}
