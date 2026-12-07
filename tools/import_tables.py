"""Rebuild the packed Plyphon tables from a pinned eurorack checkout."""

import argparse
import re
import struct
import subprocess
from pathlib import Path

from plaits_speech_tables import speech_tables

REVISION = "f4cfa7697095a28d292bff758beb51deb49b5a86"
DESTINATION = Path(__file__).resolve().parents[1] / "src"


def read_table(source, name):
    pattern = rf"\b{name}\[\](?: PROGMEM)? = \{{(.*?)\}};"
    match = re.search(pattern, source, re.S)
    if not match:
        raise ValueError(f"Upstream table {name} was not found")
    return [word.strip() for word in match[1].split(",") if word.strip()]


def import_tables(source):
    revision = subprocess.check_output(
        ["git", "-C", source, "rev-parse", "HEAD"], text=True
    ).strip()
    if revision != REVISION:
        raise ValueError(f"Expected upstream revision {REVISION}, found {revision}")
    tables = {}
    resources = {
        module: (source / module / "resources.cc").read_text(encoding="utf-8")
        for module in ("rings", "elements", "braids", "plaits", "grids", "marbles", "warps", "peaks", "edges", "streams", "frames", "yarns", "tides", "beads", "stages", "tides2")
    }
    for module, name, destination, fmt in [
        ("tides2", "lut_wavetable", "instruments/tides2/tables/shapes.i16le", "12300h"),
        ("tides2", "lut_bipolar_fold", "instruments/tides2/tables/bipolar.f32le", "1028f"),
        ("tides2", "lut_unipolar_fold", "instruments/tides2/tables/unipolar.f32le", "1028f"),
        ("stages", "lut_sine", "instruments/stages/tables/sine.f32le", "1281f"),
        ("stages", "lut_portamento_coefficient", "instruments/stages/tables/portamento.f32le", "512f"),
        ("beads", "wav_integrated_waves", "instruments/beads/tables/waves.i16le", "49920h"),
        ("frames", "lut_vca_linear", "instruments/frames/tables/vca-linear.u16le", "1025H"),
        ("frames", "lut_response_balance", "instruments/frames/tables/response-balance.u16le", "256H"),
        ("frames", "lut_increments", "instruments/frames/tables/increments.u32le", "159I"),
        ("frames", "wt_lfo_waveforms", "instruments/frames/tables/lfo-waves.u8", "4626B"),
        ("yarns", "lut_oscillator_increments", "dsp/tables/oscillator-48k.u32le", "97I"),
        ("yarns", "wav_sine", "instruments/yarns/tables/sine.i16le", "1025h"),
        ("yarns", "lut_consonance", "instruments/yarns/tables/consonance.u16le", "1536H"),
        ("edges", "lut_res_timer_count", "instruments/edges/tables/timer-count.u16le", "97H"),
        ("yarns", "lut_arpeggiator_patterns", "instruments/yarns/tables/arp-patterns.u16le", "22H"),
        ("yarns", "lut_euclidean", "instruments/yarns/tables/euclidean.u32le", "1024I"),
        ("edges", "lut_res_oscillator_increments", "instruments/edges/tables/increments.u16le", "97H"),
        ("streams", "lut_env_linear", "instruments/streams/tables/env-linear.u16le", "257H"),
        ("streams", "lut_env_expo", "instruments/streams/tables/env-expo.u16le", "257H"),
        ("streams", "lut_env_increments", "instruments/streams/tables/env-increments.u32le", "257I"),
        ("streams", "lut_lp_coefficients", "instruments/streams/tables/lp-coefficients.u32le", "640I"),
        ("streams", "lut_lorenz_rate", "instruments/streams/tables/lorenz-rate.u32le", "257I"),
        ("streams", "wav_gompertz", "instruments/streams/tables/gompertz.i16le", "1025h"),
        ("streams", "lut_log2", "instruments/streams/tables/log2.u32le", "257I"),
        ("tides", "lut_slope_compression", "instruments/tides/tables/slope.u16le", "257H"),
        ("tides", "lut_increments", "instruments/tides/tables/increments.u32le", "97I"),
        ("tides", "wav_unipolar_fold", "instruments/tides/tables/unipolar-fold.i16le", "1025h"),
        ("tides", "wav_bipolar_fold", "instruments/tides/tables/bipolar-fold.i16le", "1025h"),
        ("peaks", "lut_env_quartic", "instruments/peaks/tables/quartic.u16le", "257H"),
        ("peaks", "lut_lfo_increments", "instruments/peaks/tables/lfo-increments.u32le", "257I"),
        ("peaks", "wav_fold_power", "instruments/peaks/tables/fold-power.i16le", "1025h"),
        ("peaks", "wav_fold_sine", "instruments/peaks/tables/fold-sine.i16le", "1025h"),
        ("peaks", "lut_raised_cosine", "instruments/peaks/tables/raised-cosine.u16le", "257H"),
        ("peaks", "lut_gravity", "instruments/peaks/tables/gravity.u16le", "257H"),
        ("peaks", "lut_delay_times", "instruments/peaks/tables/pulse-delay.u16le", "257H"),
        ("peaks", "wav_digits", "instruments/peaks/tables/digits.u8", "36824B"),
        ("peaks", "wav_sine", "instruments/peaks/tables/sine.i16le", "1025h"),
        ("peaks", "wav_overdrive", "instruments/peaks/tables/overdrive.i16le", "1025h"),
        ("peaks", "lut_env_expo", "instruments/peaks/tables/expo.u16le", "257H"),
        ("peaks", "lut_env_increments", "instruments/peaks/tables/env-increments.u32le", "257I"),
        ("peaks", "lut_svf_cutoff", "instruments/peaks/tables/svf-cutoff.u16le", "257H"),
        ("peaks", "lut_svf_damp", "instruments/peaks/tables/svf-damp.u16le", "257H"),
        ("marbles", "lut_raised_cosine", "instruments/marbles/tables/raised-cosine.f32le", "257f"),
        ("marbles", "lut_logit", "instruments/marbles/tables/logit.f32le", "257f"),
        ("rings", "lut_stiffness", "dsp/modal_resonator/tables/stiffness.f32le", "257f"),
        ("rings", "lut_4_decades", "dsp/modal_resonator/tables/decay.f32le", "257f"),
        ("rings", "lut_svf_shift", "dsp/tables/filter-shift.f32le", "257f"),
        ("plaits", "lut_fm_frequency_quantizer", "dsp/tables/fm-ratios.f32le", "130f"),
        ("plaits", "lut_lpc_excitation_pulse", "instruments/plaits/tables/lpc-excitation.i8", "640b"),
        ("plaits", "wav_integrated_waves", "instruments/plaits/tables/waves.i16le", "25344h"),
        ("plaits", "lut_stiffness", "instruments/plaits/tables/stiffness.f32le", "65f"),
        ("plaits", "lut_svf_shift", "instruments/plaits/tables/shift.f32le", "257f"),
        ("plaits", "lut_sine", "instruments/plaits/tables/sine.f32le", "641f"),
        ("plaits", "lut_fold", "instruments/plaits/tables/fold.f32le", "516f"),
        ("plaits", "lut_fold_2", "instruments/plaits/tables/fold-2.f32le", "516f"),
        ("braids", "lut_env_expo", "instruments/braids/tables/envelope.u16le", "257H"),
        ("braids", "lut_env_portamento_increments", "instruments/braids/tables/envelope-rates.u32le", "128I"),
        ("braids", "wt_waves", "instruments/braids/tables/waves.u8", "33024B"),
        ("braids", "wav_sine", "instruments/braids/tables/sine.i16le", "257h"),
        ("braids", "ws_moderate_overdrive", "instruments/braids/tables/overdrive.i16le", "257h"),
        ("braids", "lut_fm_frequency_quantizer", "instruments/braids/tables/fm-ratios.u16le", "129H"),
        ("braids", "lut_oscillator_increments", "instruments/braids/tables/increments.u32le", "97I"),
        ("braids", "lut_oscillator_delays", "instruments/braids/tables/delays.u32le", "97I"),
        ("braids", "lut_svf_damp", "instruments/braids/tables/damp.u16le", "257H"),
        ("braids", "lut_svf_scale", "instruments/braids/tables/scale.u16le", "257H"),
        ("braids", "lut_resonator_coefficient", "instruments/braids/tables/resonance.u16le", "129H"),
        ("braids", "lut_resonator_scale", "instruments/braids/tables/res-gain.u16le", "129H"),
        ("braids", "lut_granular_envelope", "instruments/braids/tables/grain-env.u16le", "513H"),
        ("braids", "lut_granular_envelope_rate", "instruments/braids/tables/grain-rates.u16le", "257H"),
        ("braids", "wt_code", "instruments/braids/tables/morse.u8", "1064B"),
        ("braids", "lut_bowing_envelope", "instruments/braids/tables/bowing-envelope.u16le", "752H"),
        ("braids", "lut_bowing_friction", "instruments/braids/tables/bowing-friction.u16le", "257H"),
        ("braids", "lut_blowing_envelope", "instruments/braids/tables/blowing-envelope.u16le", "392H"),
        ("braids", "lut_flute_body_filter", "instruments/braids/tables/flute-filter.u16le", "128H"),
        ("braids", "lut_blowing_jet", "instruments/braids/tables/blowing-jet.i16le", "257h"),
        ("braids", "lut_bell", "instruments/braids/tables/bell.u16le", "257H"),
        ("braids", "wav_formant_sine", "instruments/braids/tables/formant-sine.i16le", "256h"),
        ("braids", "wav_formant_square", "instruments/braids/tables/formant-square.i16le", "256h"),
        ("braids", "ws_violent_overdrive", "instruments/braids/tables/fuzz.i16le", "257h"),
        ("braids", "ws_tri_fold", "instruments/braids/tables/triangle-fold.i16le", "257h"),
        ("braids", "ws_sine_fold", "instruments/braids/tables/sine-fold.i16le", "257h"),
        ("braids", "lut_svf_cutoff", "instruments/braids/tables/cutoff.u16le", "257H"),
        ("braids", "wt_map", "instruments/braids/tables/wave-map.u8", "256B"),
        ("grids", "lut_res_euclidean", "instruments/grids/tables/euclidean.u32le", "1024I"),
    ]:
        words = read_table(resources[module], name)
        if fmt.endswith("f"):
            values = [float(word.removesuffix("f")) for word in words]
        else:
            values = [int(word.removesuffix("UL"), 0) for word in words]
        tables[destination] = struct.pack("<" + fmt, *values)

    tables["instruments/plaits/tables/fm-banks.syx"] = b"".join(
        bytes(int(v) for v in read_table(resources["plaits"], f"syx_bank_{i}")) for i in range(3)
    )
    fm = (source / "plaits/dsp/fm/algorithms.cc").read_text(encoding="utf-8")
    body = fm.split("Algorithms<6>::opcodes_[32][6] = {")[1].split("};")[0]
    body = re.sub(r"//[^\n]*", "", body).replace("{", "").replace("}", "")
    flags = {"NO_MOD": 0, "OUTPUT": 4, "FB": 112, "FB_SRC": 64, "FB_DST": 48}
    opcodes = bytearray()
    for operator in body.split(","):
        code = 0
        for token in operator.split("|"):
            token = token.strip()
            if not token:
                continue
            if token in flags:
                code |= flags[token]
            else:
                kind, port = re.fullmatch(r"(ADD|MOD|OUT)\((\d)\)", token).groups()
                code |= {"ADD": 4 + int(port), "MOD": int(port) << 4, "OUT": int(port)}[kind]
        if operator.strip():
            opcodes.append(code)
    assert len(opcodes) == 32 * 6
    tables["instruments/plaits/tables/fm-algorithms.u8"] = opcodes

    for name, data in speech_tables(source).items():
        tables["instruments/plaits/tables/" + name] = data

    for file, names, fmt in [
        ("fm-pitch.f32le", ["lut_midi_to_increment_high", "lut_midi_to_f_high", "lut_midi_to_f_low"], "256f"),
        ("fm-detune.f32le", ["lut_detune_quantizer"], "65f"),
        ("envelope.f32le", ["lut_env_increments","lut_env_expo","lut_env_quartic"], "258f"),
        ("exciter-filter.f32le", ["lut_approx_svf_gain","lut_approx_svf_g","lut_approx_svf_r","lut_approx_svf_h"], "257f"),
        ("accent.f32le", ["lut_accent_gain_coarse","lut_accent_gain_fine"], "257f"),
        ("strikes.i16le", ["smp_sample_data"], "128013h"),
        ("air.i16le", ["smp_noise_sample"], "40963h"),
    ]:
        convert = float if fmt.endswith("f") else int
        tables[f"instruments/elements/tables/{file}"] = b"".join(
            struct.pack("<"+fmt, *(convert(v.removesuffix("f")) for v in read_table(resources["elements"], name)))
            for name in names
        )

    decimator = (source / "elements/dsp/ominous_voice.cc").read_text(encoding="utf-8")
    tables["instruments/elements/tables/fm-fir.f32le"] = struct.pack(
        "<101f", *(float(v.removesuffix("f")) for v in read_table(decimator, "kDownsamplingFilter"))
    )

    sine = read_table(resources["rings"], "lut_sine")[:4097]
    tables["dsp/tables/fm-sine.f32le"] = struct.pack(
        "<4097f", *(float(v.removesuffix("f")) for v in sine)
    )

    clouds = (source / "clouds/resources.cc").read_text(encoding="utf-8")
    for name, size in [("sine_window_4096", 4096), ("sin", 1281)]:
        values = (float(x) for x in read_table(clouds, "lut_" + name))
        tables[f"instruments/clouds/tables/{name}.f32le"] = struct.pack(f"<{size}f", *values)
    atan = (source / "stmlib/dsp/atan.cc").read_text(encoding="utf-8")
    data = atan.split("atan_lut[513] = {", 1)[1].split("}", 1)[0]
    tables["instruments/clouds/tables/atan.u16le"] = struct.pack("<513H", *(int(x.strip(), 0) for x in data.split(",") if x.strip()))

    bank = resources["warps"]
    oscillator = [float(x) for name in ("sin", "midi_to_f_high", "midi_to_f_low") for x in read_table(bank, "lut_" + name)]
    tables["instruments/warps/tables/carrier.f32le"] = struct.pack(f"<{len(oscillator)}f", *oscillator)
    bands = [float(x) for name in read_table(bank, "filter_bank_table") for x in read_table(bank, name)]
    fir = (source / "warps/dsp/sample_rate_conversion_filters.h").read_text(encoding="utf-8")
    filters = []
    for factor, length in [(3, 36), (4, 48)]:
        for direction in ["DOWN", "UP"]:
            body = fir.split(f"struct SRC_FIR<SRC_{direction}, {factor}, {length}>", 1)[1]
            filters.extend(float(x) for x in read_table(body, "h"))
    tables["instruments/warps/tables/vocoder.f32le"] = struct.pack("<224f", *bands, *filters)

    # Both Edges triangle banks point to the same sine in their upper zones.
    tables["instruments/edges/tables/triangles.u8"] = b"".join(
        bytes(int(v) for v in read_table(resources["edges"], f"wav_res_bandlimited_{family}_{zone}"))
        for family, zones in [("triangle", 7), ("nes_triangle", 6)] for zone in range(zones)
    )
    # Codes 0 through 128 all select the native DAC rate (65536 wraps to zero on AVR).
    holds = read_table(resources["edges"], "lut_res_bitcrusher_increments")
    tables["instruments/edges/tables/hold.u16le"] = struct.pack("<128H", *(int(v) & 65535 for v in holds[128:]))

    tables["instruments/braids/tables/combs.i16le"] = b"".join(
        struct.pack("<257h", *(int(word) for word in read_table(resources["braids"], f"wav_bandlimited_comb_{zone}")))
        for zone in range(15)
    )

    curves = ("inverse_tan", "inverse_sin", "linear", "bump", "double_bump")
    tables["instruments/plaits/tables/shaper.i16le"] = b"".join(
        struct.pack("<257h", *(int(word) for word in read_table(resources["plaits"], f"lut_ws_{curve}")))
        for curve in curves
    )

    names = read_table(resources["tides"], "waveform_table")[:12]
    tables["instruments/tides/tables/shapes.i16le"] = b"".join(
        struct.pack("<2049h", *(int(word) for word in read_table(resources["tides"], name)))
        for name in names
    )

    source_ratios = (source / "tides2/poly_slope_generator.cc").read_text(encoding="utf-8")
    packed = bytearray()
    for bank in ("control", "audio"):
        body = source_ratios.split(f"::{bank}_ratio_table_[21]", 1)[1].split("};", 1)[0]
        entries = re.findall(r"\{\s*([\d.]+)f,\s*(\d+)\s*\}", body)
        if len(entries) != 21 * 4:
            raise ValueError(f"Expected 21 four-lane Tides 2018 {bank} ratios")
        for factor, period in entries:
            packed.extend(struct.pack("<fB", float(factor), int(period)))
    tables["instruments/tides2/tables/ratios.bin"] = packed

    # The Tides output filter reads only the upper 16 bits of each coefficient.
    cutoff = read_table(resources["tides"], "lut_cutoff")
    tables["instruments/tides/tables/cutoff.u16le"] = struct.pack(
        "<513H", *(int(word, 0) >> 16 for word in cutoff)
    )

    shapes = ("in_quartic", "out_quartic", "in_out_sine", "in_out_bounce")
    tables["instruments/frames/tables/easing.u16le"] = b"".join(
        struct.pack("<1025H", *(int(word) for word in read_table(resources["frames"], f"lut_easing_{shape}")))
        for shape in shapes
    )

    quadrature = bytearray()
    for waveform in ("harmonics", "buzzy"):
        for component in ("i", "q"):
            words = read_table(resources["warps"], f"wav_{waveform}_{component}")
            quadrature.extend(struct.pack("<1025h", *(round(float(v) * 32767) for v in words)))
    tables["instruments/warps/tables/quadrature.i16le"] = quadrature

    fold = read_table(resources["warps"], "lut_bipolar_fold")
    tables["instruments/warps/tables/fold.i16le"] = struct.pack(
        "<4097h", *(round(float(word.removesuffix("f")) * 32768) for word in fold)
    )

    units = (source / "stmlib/dsp/units.cc").read_text(encoding="utf-8")
    ratios = read_table(units, "lut_pitch_ratio_high") + read_table(units, "lut_pitch_ratio_low")
    tables["dsp/tables/pitch-ratio.f32le"] = struct.pack(
        "<512f", *(float(v.removesuffix("f")) for v in ratios)
    )

    distributions = bytearray()
    for bias in range(5):
        for spread in range(9):
            words = read_table(resources["marbles"], f"dist_icdf_{bias}_{spread}")
            distributions.extend(struct.pack("<387f", *(float(v.removesuffix("f")) for v in words)))
    tables["instruments/marbles/tables/distributions.f32le"] = distributions

    branches = (source / "branches/branches.cc").read_text(encoding="utf-8")
    thresholds = read_table(branches, "linear_table")
    tables["instruments/branches/tables/thresholds.u16le"] = struct.pack(
        "<256H", *(int(word) for word in thresholds)
    )

    maps = bytearray()
    for i in range(25):
        words = read_table(resources["grids"], f"node_{i}")
        maps.extend(struct.pack("96B", *(int(word, 0) for word in words)))
    tables["instruments/grids/tables/drum-map.u8"] = maps

    oscillator = (source / "braids/digital_oscillator.cc").read_text(encoding="utf-8")
    formants = bytearray()
    for name in ("formant_f_data", "formant_a_data"):
        array = oscillator.split(name + "[", 1)[1].split("= {", 1)[1].split("};", 1)[0]
        numbers = re.findall(r"\d+", re.sub(r"//[^\n]*", "", array))
        formants.extend(struct.pack("<125h", *map(int, numbers)))
    tables["instruments/braids/tables/formants.i16le"] = formants

    definitions = oscillator.split("wavetable_definitions[] = {", 1)[1].split("};", 1)[0]
    banks = bytearray()
    for count, indices in re.findall(r"\{\s*(\d+)\s*,\s*\{([^}]+)\}", definitions):
        waves = [int(word.strip()) for word in indices.split(",")]
        banks.extend(struct.pack("18B", int(count), *waves, *([waves[-1]] * (17 - len(waves)))))
    if len(banks) != 20 * 18:
        raise ValueError("Expected twenty Braids wavetable banks")
    tables["instruments/braids/tables/banks.u8"] = banks

    for name, data in tables.items():
        (DESTINATION / name).write_bytes(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Path to the eurorack source checkout")
    import_tables(parser.parse_args().source)
