"""Pack the Plaits speech tables and decode the factory LPC words once at import."""

import re
import struct


def numbers(source, name):
    body = source.split(name + "[", 1)[1].split("= {", 1)[1].split("};", 1)[0]
    body = re.sub(r"//[^\n]*", "", body)
    return [int(n, 0) for n in re.findall(r"-?(?:0x[0-9a-fA-F]+|\d+)", body)]


def decode_words(data, luts):
    bit = 0
    frames = bytearray()
    starts = []

    def read(count):
        nonlocal bit
        value = 0
        for _ in range(count):
            value = 2 * value + ((data[bit // 8] >> (bit % 8)) & 1)
            bit += 1
        return value

    while bit < 8 * len(data):
        frame = [0] * 12
        starts.append(len(frames) // 14)
        while True:
            energy = read(4)
            if energy == 15:
                bit = (bit + 7) // 8 * 8
                break
            frame[0] = luts[0][energy]
            if energy:
                repeat = read(1)
                frame[1] = luts[1][read(6)]
                if not repeat:
                    widths = [5, 5, 4, 4] + ([4, 4, 4, 3, 3, 3] if frame[1] else [])
                    for i, width in enumerate(widths, 2):
                        frame[i] = luts[i][read(width)]
            frames.extend(struct.pack("<BBhh8b", *frame))
    starts.append(len(frames) // 14)
    return frames, starts


def speech_tables(source):
    def read(file):
        return (source / "plaits/dsp/speech" / (file + ".cc")).read_text(encoding="utf-8")

    controller = read("lpc_speech_synth_controller")
    luts = [numbers(controller, name + "_lut_") for name in
            ["energy", "period"] + [f"k{i}" for i in range(10)]]
    words = read("lpc_speech_synth_words")
    data = bytearray()
    boundaries = bytearray()
    directory = bytearray()
    for i in range(5):
        frames, starts = decode_words(numbers(words, f"bank_{i}"), luts)
        directory.extend(struct.pack("<HHH", len(data) // 14, len(boundaries) // 2, len(starts) - 1))
        boundaries.extend(struct.pack(f"<{len(starts)}H", *starts))
        data.extend(frames)

    phonemes = numbers(read("lpc_speech_synth_phonemes"), "phonemes_")
    assert len(phonemes) == 15 * 12
    vowel_frames = b"".join(struct.pack("<BBhh8b", *phonemes[i:i+12])
                            for i in range(0, len(phonemes), 12))
    return {
        "lpc-frames.bin": data,
        "lpc-words.u16le": directory + boundaries,
        "lpc-phonemes.bin": vowel_frames,
        "formants.u8": bytes(numbers(read("naive_speech_synth"), "phonemes_")),
        "sam.u8": bytes(numbers(read("sam_speech_synth"), "phonemes_")),
    }
