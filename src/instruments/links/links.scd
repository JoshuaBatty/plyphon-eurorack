SynthDef("eurorack.links", { |input_a=0, input_b=0, input_c=0, input_d=0, input_e=0, input_f=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var e = In.ar(input_e, 1);
    var f = In.ar(input_f, 1);
    Out.ar(out, [a, a, a, b + c, b + c, (d + e + f) / 3]);
})
