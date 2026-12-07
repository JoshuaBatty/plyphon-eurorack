SynthDef("eurorack.blades", {
    |input_a=0, input_b=0, freq_a=600, freq_b=1200, mode_a=0, mode_b=0, drive_a=0, drive_b=0,
    resonance=0.2, routing=0, out=0, input_pitch_a=(-1), input_pitch_b=(-1),
    input_fm_a=(-1), input_fm_b=(-1), input_res_a=(-1), input_res_b=(-1),
    input_mode_a=(-1), input_mode_b=(-1), input_drive_a=(-1), input_drive_b=(-1), input_routing=(-1),
    fm_depth_a=0, fm_depth_b=0, res_depth_a=0, res_depth_b=0, routing_depth=0,
    shape_a=0, shape_b=0, resonance_b=(-1), couple=0, b_source=0|
    var jack = { |bus| In.ar(bus.max(0)) * (bus >= 0) };
    var pitch = { |bus, fm, depth| 2 ** ((jack.value(bus) + (jack.value(fm) * depth)) * 5).clip(-12,12) };
    var drive = { |knob, bus| (knob * 6 + jack.value(bus) * 2.5 + ((bus < 0) * 0.55)).max(0) };
    var a = In.ar(input_a);
    var b = jack.value(input_b);
    var fa = pitch.value(input_pitch_a, input_fm_a, fm_depth_a) * freq_a;
    var fb = pitch.value(input_pitch_b, input_fm_b, fm_depth_b) *
        Select.ar(couple, [DC.ar(1) * freq_b, fa * (freq_b / 380)]);
    var route = (jack.value(input_routing) * routing_depth + routing).clip(0, 1);
    var ra = jack.value(input_res_a) * res_depth_a + resonance;
    var rb = jack.value(input_res_b) * res_depth_b + Select.kr(resonance_b >= 0, [resonance, resonance_b]);
    var first = EurorackBladesCell.ar(a, fa, ra, jack.value(input_mode_a) + mode_a, drive.value(drive_a, input_drive_a), shape_a);
    var series = (route * 2 - 1).clip(0, 1);
    var normal = a - ((a - first) * series);
    var legacy = b - ((b - first) * route);
    var source = Select.ar(b_source, [Select.ar(input_b < 0, [legacy, normal]), normal, b]);
    var second = EurorackBladesCell.ar(source, fb, rb, jack.value(input_mode_b) + mode_b, drive.value(drive_b, input_drive_b), shape_b);
    Out.ar(out, [first, second, first - ((first - second) * route)]);
})
