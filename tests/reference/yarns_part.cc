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
  int last_note = 0, velocity = 0;
  void OnInternalNoteOn(int, int note, int vel) {
    active.push_back(note);
    last_note = note;
    velocity = vel;
  }
  void OnInternalNoteOff(int, int note) {
    active.erase(std::remove(active.begin(), active.end(), note), active.end());
  }
} midi_handler;
}
#include "yarns/part.cc"

// Run with the "phrase" argument to capture recorded, transposed and overdubbed steps.
void phrase() {
  static yarns::Part p;
  p.Init();
  p.mutable_midi_settings()->out_mode = yarns::MIDI_OUT_MODE_GENERATED_EVENTS;
  auto& s = *p.mutable_sequencer_settings();
  s.clock_division = 9;
  s.gate_length = 1;
  p.StartRecording();
  p.RecordStep(yarns::SEQUENCER_STEP_REST);
  p.NoteOn(0, 60, 80);
  p.NoteOff(0, 60);
  p.RecordStep(yarns::SEQUENCER_STEP_TIE);
  p.PitchBend(0, 15000);
  p.NoteOn(0, 67, 90);
  p.NoteOff(0, 67);
  p.NoteOn(0, 54, 78);
  p.NoteOff(0, 54);
  p.StopRecording();
  p.Start(false);
  auto& out = yarns::midi_handler;
  out.last_note = out.velocity = 0;
  for (int tick = 0; tick < 96; ++tick) {
    if (tick == 24) p.NoteOn(0, 127, 100);
    if (tick == 49) { p.NoteOff(0, 127); p.NoteOn(0, 0, 100); }
    if (tick == 63) p.NoteOff(0, 0);
    if (tick == 72) {
      p.StartRecording();
      p.RecordStep(yarns::SEQUENCER_STEP_TIE);
      p.NoteOn(0, 69, 7);
      p.NoteOff(0, 69);
      p.StopRecording();
    }
    p.Clock();
    std::printf("%d %d %d %d\n", tick, out.last_note, int(!out.active.empty()), out.velocity);
  }
}

int main(int argc, char**) {
  if (argc > 1) { phrase(); return 0; }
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
