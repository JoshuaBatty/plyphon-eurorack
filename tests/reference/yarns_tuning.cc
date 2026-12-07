// Compile with -DTEST -I<upstream>, yarns/{just_intonation_processor,resources}.cc.
#include <cstdio>
#include "yarns/just_intonation_processor.h"

int main() {
  yarns::JustIntonationProcessor tuning;
  tuning.Init();
  const int notes[] = {60, 64, 67, 71};
  int previous = 0;
  for (int i = 0; i < 48; ++i) {
    int mask = ((i * 11) ^ (i >> 2)) & 15;
    for (int lane = 0; lane < 4; ++lane) {
      int bit = 1 << lane;
      if ((mask ^ previous) & bit) {
        if (mask & bit) std::printf("%d %d %d\n", i, lane, tuning.NoteOn(notes[lane]));
        else tuning.NoteOff(notes[lane]);
      }
    }
    previous = mask;
  }
}
