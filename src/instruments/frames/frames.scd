SynthDef("eurorack.frames", { |input_a=0, input_b=0, input_c=0, input_d=0, frame=0, offset=0, start_a=1, end_a=0, start_b=0, end_b=0, start_c=0, end_c=0, start_d=0, end_d=1, out=0, curve_a=1, curve_b=1, curve_c=1, curve_d=1|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var start = [start_a,start_b,start_c,start_d], end = [end_a,end_b,end_c,end_d];
    var linear = start + ((end-start)*frame);
    var gain = EurorackFrameCurves.kr(frame,start,end,[curve_a,curve_b,curve_c,curve_d],linear);
    var lanes = ([a,b,c,d]+offset) * gain;
    Out.ar(out, lanes ++ [lanes.sum]);
})
