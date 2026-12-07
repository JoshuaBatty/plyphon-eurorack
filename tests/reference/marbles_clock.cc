// Produce the Marbles T gate hashes in tests/it/clocked.rs.
#include <cinttypes>
#include <cstdio>

#include "marbles/random/t_generator.h"

uint64_t render(bool external, int model) {
  marbles::RandomGenerator rng{};
  marbles::RandomStream stream{};
  marbles::TGenerator generator{};
  rng.Init(42);
  stream.Init(&rng);
  generator.Init(&stream, 32000.0f);
  generator.set_model(static_cast<marbles::TGeneratorModel>(model));
  generator.set_rate(external ? 0.0f : 48.0f);
  generator.set_bias(0.73f);
  generator.set_jitter(0.31f);
  generator.set_deja_vu(0.17f);
  generator.set_length(7);
  generator.set_pulse_width_mean(0.62f);
  generator.set_pulse_width_std(0.43f);

  uint64_t hash = 14695981039346656037ULL;
  stmlib::GateFlags previous = 0;
  float master, input, slaves[2];
  marbles::Ramps ramps{&input, &master, {&slaves[0], &slaves[1]}};
  for (int i = 0; i < 65536; ++i) {
    bool reset = i == 32768;
    stmlib::GateFlags clock = stmlib::ExtractGateFlags(previous, i % 1199 < 211);
    previous = clock;
    bool gates[2];
    generator.Process(external, &reset, &clock, ramps, gates, 1);
    uint8_t frame = gates[0] | ((master < 0.5f) << 1) | (gates[1] << 2);
    hash = (hash ^ frame) * 1099511628211ULL;
  }
  return hash;
}

int main() {
  for (int external = 0; external < 2; ++external) {
    for (int model = 0; model < 7; ++model) {
      std::printf("%d %d %016" PRIx64 "\n", external, model + 1,
                  render(external, model));
    }
  }
}
