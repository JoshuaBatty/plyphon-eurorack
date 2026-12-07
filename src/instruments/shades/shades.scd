SynthDef("eurorack.shades", { |input_a=0, input_b=0, input_c=0, gain_a=1, gain_b=0, gain_c=0, offset_a=0, offset_b=0, offset_c=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var x = (a + offset_a) * gain_a, y = (b + offset_b) * gain_b, z = (c + offset_c) * gain_c;
    Out.ar(out, [x, x + y, x + y + z]);
})
