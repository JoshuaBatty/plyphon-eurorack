SynthDef("eurorack.veils", {
    |input_a=0, input_b=0, input_c=0, input_d=0,
    input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0,
    level_a=0, level_b=0, level_c=0, level_d=0, curve_a=0, curve_b=0, curve_c=0, curve_d=0,
    cascade=0, out=0, cv_source_a=0, cv_source_b=0, cv_source_c=0, cv_source_d=0,
    cv_amount_a=1, cv_amount_b=1, cv_amount_c=1, cv_amount_d=1,
    break_a=0, break_b=0, break_c=0|
    var sources = [cv_source_a, cv_source_b, cv_source_c, cv_source_d];
    var amounts = [cv_amount_a, cv_amount_b, cv_amount_c, cv_amount_d];
    var cvBuses = [input_cv_a, input_cv_b, input_cv_c, input_cv_d];
    var levels = [level_a, level_b, level_c, level_d];
    var curves = [curve_a, curve_b, curve_c, curve_d];
    var lanes = [input_a, input_b, input_c, input_d].collect { |bus, i|
        var cv = Select.ar(sources[i], [In.ar(cvBuses[i]), DC.ar(1.6)]);
        var drive = (cv.clip(-2.4, 2.4) * amounts[i]) + levels[i];
        var exponent = (1 - (0.9 * curves[i])).reciprocal;
        var amplified = In.ar(bus) * drive.max(0).pow(exponent);
        amplified.clip(-2.28, 2.28)
    };
    Out.ar(out, EurorackMixer.outputs(lanes, [break_a, break_b, break_c], cascade, 2.28));
})
