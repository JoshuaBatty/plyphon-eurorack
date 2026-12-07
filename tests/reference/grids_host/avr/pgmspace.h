#pragma once

#include <cstdint>
#include <cstring>

// On a desktop the firmware's flash-resident lookup tables are directly readable.
#define PROGMEM
using prog_char = char;
using prog_uint8_t = uint8_t;
using prog_uint16_t = uint16_t;
using prog_uint32_t = uint32_t;
#define pgm_read_byte(address) (*(address))
#define pgm_read_word(address) (*(address))
#define pgm_read_dword(address) (*(address))
#define memcpy_P std::memcpy
#define strncpy_P std::strncpy
