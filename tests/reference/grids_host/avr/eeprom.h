#pragma once

#include <cstdint>

// Settings storage for a fresh module. The driver sets its options explicitly.
inline uint8_t eeprom_read_byte(const uint8_t*) { return 0; }
inline void eeprom_write_byte(uint8_t*, uint8_t) {}
