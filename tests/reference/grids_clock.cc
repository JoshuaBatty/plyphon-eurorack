// Produce the Grids edge hashes in tests/it/clocked.rs.
#include <cinttypes>
#include <cstdio>
#include <initializer_list>

#include "grids/pattern_generator.h"

uint64_t render(bool euclidean, bool clock_output, int ticks) {
  using grids::PatternGenerator;
  PatternGenerator::Reset();
  avrlib::Random::Seed(0x21);
  auto* settings = PatternGenerator::mutable_settings();
  if (euclidean) {
    // ADC codes for lengths of three, five and seven steps.
    settings->options.euclidean_length[0] = 16;
    settings->options.euclidean_length[1] = 32;
    settings->options.euclidean_length[2] = 48;
  } else {
    settings->options.drums.x = 73;
    settings->options.drums.y = 149;
    settings->options.drums.randomness = 191;
  }
  settings->density[0] = 134;
  settings->density[1] = 89;
  settings->density[2] = 205;
  PatternGenerator::set_output_mode(euclidean ? grids::OUTPUT_MODE_EUCLIDEAN
                                              : grids::OUTPUT_MODE_DRUMS);
  PatternGenerator::set_output_clock(clock_output);
  uint64_t hash = 14695981039346656037ULL;
  for (int edge = 0; edge < 256; ++edge) {
    if (edge == 109) PatternGenerator::Reset();
    PatternGenerator::TickClock(ticks);
    hash = (hash ^ (PatternGenerator::state() & 63)) * 1099511628211ULL;
  }
  return hash;
}

int main() {
  for (int mode = 0; mode < 2; ++mode) {
    for (int clock = 0; clock < 2; ++clock) {
      for (int ticks : {6, 3, 1}) {
        std::printf("%d %d %d %016" PRIx64 "\n", mode, clock, ticks,
                    render(mode, clock, ticks));
      }
    }
  }
}
