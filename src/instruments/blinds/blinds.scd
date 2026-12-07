SynthDef("eurorack.blinds", {
    |input_a=0, input_b=0, input_c=0, input_d=0,
    input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0,
    gain_a=0, gain_b=0, gain_c=0, gain_d=0, depth_a=1, depth_b=1, depth_c=1, depth_d=1,
    cascade=0, out=0, source_a=0, source_b=0, source_c=0, source_d=0,
    break_a=0, break_b=0, break_c=0|
    var sources = [source_a, source_b, source_c, source_d];
    var cvBuses = [input_cv_a, input_cv_b, input_cv_c, input_cv_d];
    var gains = [gain_a, gain_b, gain_c, gain_d];
    var depths = [depth_a, depth_b, depth_c, depth_d];
    var lanes = [input_a, input_b, input_c, input_d].collect { |bus, i|
        var signal = Select.ar(sources[i], [In.ar(bus), DC.ar(1)]);
        var gain = gains[i] + (In.ar(cvBuses[i]) * depths[i]);
        signal * gain.clip(-2, 2)
    };
    Out.ar(out, EurorackMixer.outputs(lanes, [break_a, break_b, break_c], cascade, 2.4));
})
