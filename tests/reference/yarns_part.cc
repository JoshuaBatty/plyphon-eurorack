// Compile with -DTEST -I<upstream>, yarns/{voice,resources,just_intonation_processor}.cc
// and stmlib/utils/random.cc. Tap the original Part's generated MIDI events.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <vector>

#define YARNS_MIDI_HANDLER_H_
namespace yarns {
struct EventSink {
  std::vector<int> active;
  void OnInternalNoteOn(int, int note, int) { active.push_back(note); }
  void OnInternalNoteOff(int, int note) {
    active.erase(std::remove(active.begin(), active.end(), note), active.end());
  }
} midi_handler;
}
#include "yarns/part.cc"

int main() {
  for (int case_id = 0; case_id < 28; ++case_id) {
    static yarns::Part parts[28];
    auto& p = parts[case_id];
    p.Init();
    auto& s = *p.mutable_sequencer_settings();
    s.clock_division = 9;
    s.gate_length = 2;
    s.arp_range = 1 + case_id % 4;
    s.arp_pattern = case_id % 22;
    s.arp_direction = case_id % 6;
    if (case_id >= 22) {
      s.euclidean_length = 5 + case_id - 22;
      s.euclidean_fill = 4;
      s.euclidean_rotate = 2;
    }
    p.mutable_midi_settings()->out_mode = yarns::MIDI_OUT_MODE_GENERATED_EVENTS;
    p.NoteOn(0, 67, 100);
    p.NoteOn(0, 60, 100);
    p.NoteOn(0, 64, 100);
    p.Start(false);
    stmlib::Random::Seed(0x21);
    yarns::midi_handler.active.clear();
    uint32_t hash = 2166136261u;
    for (int tick = 0; tick < 192; ++tick) {
      if (tick == 44) p.NoteOff(0, 60);
      if (tick == 56) p.NoteOn(0, 60, 100);
      if (tick == 96) {
        p.Start(false);
        yarns::midi_handler.active.clear();
      }
      p.Clock();
      const auto& notes = yarns::midi_handler.active;
      for (int i = 0; i < 4; ++i) {
        hash = (hash ^ (i < int(notes.size()) ? notes[i] + 1 : 0)) * 16777619u;
      }
    }
    std::printf("%d %u\n", case_id, hash);
  }
}
