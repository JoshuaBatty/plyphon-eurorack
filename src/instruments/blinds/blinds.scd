SynthDef("eurorack.blinds", { |input_a=0, input_b=0, input_c=0, input_d=0, input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0, gain_a=0, gain_b=0, gain_c=0, gain_d=0, depth_a=1, depth_b=1, depth_c=1, depth_d=1, cascade=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var cv_a = In.ar(input_cv_a, 1);
    var cv_b = In.ar(input_cv_b, 1);
    var cv_c = In.ar(input_cv_c, 1);
    var cv_d = In.ar(input_cv_d, 1);
    var lanes = [a,b,c,d] * ([gain_a,gain_b,gain_c,gain_d] + ([cv_a,cv_b,cv_c,cv_d] * [depth_a,depth_b,depth_c,depth_d]));
    Out.ar(out, lanes.collect { |lane,i| Select.ar(cascade, [lane, lanes.copyRange(0,i).sum]) });
})
