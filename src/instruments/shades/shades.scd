SynthDef("eurorack.shades", {
    |input_a=0, input_b=0, input_c=0, gain_a=1, gain_b=0, gain_c=0,
    offset_a=0, offset_b=0, offset_c=0, out=0,
    source_a=0, source_b=0, source_c=0, mode_a=0, mode_b=0, mode_c=0,
    break_a=0, break_b=0|
    var sources = [source_a, source_b, source_c];
    var modes = [mode_a, mode_b, mode_c];
    var gains = [gain_a, gain_b, gain_c];
    var offsets = [offset_a, offset_b, offset_c];
    var lanes = [input_a, input_b, input_c].collect { |bus, i|
        var signal = Select.ar(sources[i], [In.ar(bus), DC.ar(1), DC.ar(2), DC.ar(0)]);
        var position = gains[i].clip(-1, 1);
        var gain = Select.kr(modes[i], [position, (position + 1) * 0.5]);
        (signal + offsets[i]) * gain
    };
    Out.ar(out, EurorackMixer.outputs(lanes, [break_a, break_b], 1, 2.4));
})
