// Compare complete X1/X2/X3/Y frames with the desktop build of the original generators.
#include <cstdio>
#include "marbles/random/x_y_generator.h"
#include "marbles/scale_recorder.h"

namespace marbles {
// Extract this initializer from marbles/settings.cc when building the driver.
#include "marbles_presets.inc"
}

void learned_scale() {
  using namespace marbles;
  ScaleRecorder recorder{};
  recorder.Init();
  for (float pitch : {0.12f, 4.4f, 7.9f, 12.0f, 11.95f, 4.5f, -11.8f, 4.45f, -0.12f}) {
    recorder.NewNote(pitch / 12.0f);
    recorder.AcceptNote();
  }
  Scale scale{};
  if (!recorder.ExtractScale(&scale)) return;
  Quantizer q{};
  q.Init(scale);
  for (float steps : {0.65f, 0.78f, 1.0f}) {
    for (float pitch : {-8.0f, -4.0f, 0.3f, 4.4f, 7.9f, 10.5f}) {
      float out = q.Process(pitch / 12.0f, 2.0f * steps - 1.0f, false);
      std::printf("%.9g %.9g %.9g\n", steps, pitch, out * 12.0f);
    }
  }
}

int main(int argc, char**) {
  if (argc > 1) {
    learned_scale();
    return 0;
  }
  using namespace marbles;
  for (int scenario = 0; scenario < 8; ++scenario) {
    RandomGenerator t_rng{}, xy_rng{};
    RandomStream t_stream{}, xy_stream{};
    TGenerator t{};
    XYGenerator xy{};
    t_rng.Init(42);
    xy_rng.Init(42);
    t_stream.Init(&t_rng);
    xy_stream.Init(&xy_rng);
    t.Init(&t_stream, 32000);
    xy.Init(&xy_stream, 32000);
    t.set_rate(48.0f);
    t.set_jitter(0.25f);
    t.set_bias(0.47f);
    t.set_length(7);
    t.set_deja_vu(0.17f);
    t.set_model(T_GENERATOR_MODEL_CLUSTERS);
    t.set_pulse_width_mean(0.5f);
    for (int i = 0; i < 6; ++i) {
      for (int lane = 0; lane < 4; ++lane)
        xy.LoadScale(lane, i, preset_scales[i]);
    }
    GroupSettings x{}, y{};
    x.control_mode = ControlMode(scenario % 3);
    x.voltage_range = VoltageRange(scenario % 3);
    x.register_mode = scenario >= 5;
    x.spread = 0.71f;
    x.bias = 0.32f;
    x.steps = scenario == 0 ? 0.11f : scenario == 4 ? 0.5f : 0.83f;
    x.length = 7;
    x.deja_vu = scenario == 3 ? 0.5f : scenario == 4 ? 0.88f : 0.0f;
    x.scale_index = scenario % 6;
    y.voltage_range = VOLTAGE_RANGE_FULL;
    y.bias = 0.65f;
    y.spread = 0.59f;
    y.steps = scenario % 2 ? 0.15f : 0.89f;
    y.length = 1;
    y.scale_index = x.scale_index;
    y.ratio = {1, scenario % 2 ? 2 : 6};
    const int clocks[] = {0, 1, 2, 3, 4, 2, 2, 2};
    ClockSource source = ClockSource(clocks[scenario]);
    float external = 0, master = 0, slaves[2]{}, output[4]{};
    Ramps ramps{&external, &master, {&slaves[0], &slaves[1]}};
    stmlib::GateFlags previous = 0;
    if (source == CLOCK_SOURCE_EXTERNAL) {
      // The host has an explicit clock connection. Skip the normalization-pin settling time.
      for (int j = 0; j < 15; ++j)
        xy.Process(source, x, y, &previous, ramps, output, 1);
    }
    for (int i = 0; i < 32768; ++i) {
      bool reset = i == 16000;
      auto flags = stmlib::ExtractGateFlags(previous, i % 777 < 90);
      previous = flags;
      bool gates[2];
      t.Process(false, &reset, &flags, ramps, gates, 1);
      x.register_value = (float((i / 4000) % 5) * 5.0f - 11.0f) / 120.0f + 0.5f;
      xy.Process(source, x, y, &reset, &flags, ramps, output, 1);
      if (i % 1237 == 644) {
        std::printf("%d %d %.9g %.9g %.9g %.9g\n", scenario, i,
            output[0] * 12.0f, output[1] * 12.0f, output[2] * 12.0f, output[3] * 12.0f);
      }
    }
  }
}
