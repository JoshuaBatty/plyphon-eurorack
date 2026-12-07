// Build with -std=c++17 -DTEST -fwrapv, the upstream include path and frames/resources.cc.
#include <cstdio>
#include "frames/keyframer.cc"

int main() {
  frames::Keyframer frames{};
  frames.Clear();
  for (int i = 0; i < 64; ++i) {
    uint16_t gains[4];
    for (int lane = 0; lane < 4; ++lane) {
      gains[lane] = (i * 20113 + lane * 17027) & 65535;
    }
    frames.AddKeyframe(400 + 980 * i, gains);
  }
  for (int i = 0; i < 63; ++i) {
    int timestamp = 400 + i * 980 + 1 + (i * 47) % 978;
    for (int lane = 0; lane < 4; ++lane) {
      frames.mutable_settings(lane)->easing_curve =
          static_cast<frames::EasingCurve>((i + lane) % 6);
    }
    frames.Evaluate(timestamp);
    std::printf("%d %u %u %u %u\n", timestamp,
        frames.level(0), frames.level(1), frames.level(2), frames.level(3));
  }
}
