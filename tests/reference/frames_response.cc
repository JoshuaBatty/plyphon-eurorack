// Build with the pinned Frames keyframer and resource tables.
#include <cstdio>
#include "frames/keyframer.cc"

int main() {
  const unsigned settings[] = {0, 47, 172, 255};
  const unsigned levels[] = {0, 7, 64, 511, 4096, 16000, 32768, 48000, 65472, 65535};
  for (unsigned gain : levels) {
    std::printf("%u", gain);
    for (unsigned response : settings) {
      std::printf(" %u", frames::Keyframer::ConvertToDacCode(gain, response));
    }
    std::putchar('\n');
  }
}
