#pragma once

#include <cstdint>

namespace avrlib {

// Portable forms of the AVR multiply and crossfade used by the pattern core.
inline uint8_t U8Mix(uint8_t a, uint8_t b, uint8_t balance) {
  return (a * (255 - balance) + b * balance) >> 8;
}

inline uint16_t U8U8Mul(uint8_t a, uint8_t b) { return a * b; }
inline uint8_t U8U8MulShift8(uint8_t a, uint8_t b) { return (a * b) >> 8; }

}  // namespace avrlib
