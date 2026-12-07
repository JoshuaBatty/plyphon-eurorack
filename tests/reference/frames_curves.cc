// Build with -std=c++17 -DTEST -fwrapv -I/path/to/eurorack and frames/resources.cc.
// Easing is inline in the implementation file. One row gives 16-bit levels
// for an ascending and a descending channel in each of the six curves.
#include <cstdio>
#include "frames/keyframer.cc"

int main(int argc, char**) {
  frames::Keyframer frames{};
  const int from[] = {2000, 61000, 0, 65535};
  const int to[] = {60000, 1234, 65535, 0};
  const int points[] = {0, 1, 63, 64, 8193, 11591, 17603, 23719, 32767,
                        32768, 39981, 47645, 54821, 60001, 65534, 65535, 65536};
  auto print_row = [&](int scale) {
    std::printf("%d", scale);
    for (int i = 0; i < 6; ++i) {
      auto curve = static_cast<frames::EasingCurve>(i);
      // At the final endpoint the patch selects the second stored value.
      for (int lane = 0; lane < 4; ++lane) {
        unsigned level = scale == 65536 ? to[lane] :
            frames.Easing(from[lane], to[lane], scale, curve);
        std::printf(" %u", level);
      }
    }
    std::puts("");
  };
  if (argc > 1) {
    for (int scale = 0; scale <= 65536; ++scale) print_row(scale);
  } else {
    for (int scale : points) print_row(scale);
  }
}
