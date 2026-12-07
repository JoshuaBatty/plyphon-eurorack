SynthDef("eurorack.veils", { |input_a=0, input_b=0, input_c=0, input_d=0, input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0, level_a=0, level_b=0, level_c=0, level_d=0, curve_a=0, curve_b=0, curve_c=0, curve_d=0, cascade=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var cv_a = In.ar(input_cv_a, 1);
    var cv_b = In.ar(input_cv_b, 1);
    var cv_c = In.ar(input_cv_c, 1);
    var cv_d = In.ar(input_cv_d, 1);
    var cv = ([cv_a,cv_b,cv_c,cv_d] + [level_a,level_b,level_c,level_d]).clip(0,1);
    var exponential = ((cv * 4).exp - 1) / (4.exp - 1);
    var lanes = [a,b,c,d] * (cv + ([curve_a,curve_b,curve_c,curve_d] * (exponential-cv)));
    Out.ar(out, lanes.collect { |lane,i| Select.ar(cascade, [lane, lanes.copyRange(0,i).sum]) });
})
