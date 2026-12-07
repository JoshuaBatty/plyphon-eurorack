SynthDef("eurorack.grids", { |input_clock=0, input_reset=0, x=0.5, y=0.5, kick=0.5, snare=0.5, hat=0.5, chaos=0, mode=0, length1=16, length2=16, length3=16, out=0, resolution=0, output_clock=0, gate_mode=0, tempo=0, swing=0|
    var clock = In.ar(input_clock, 1);
    var reset = In.ar(input_reset, 1);
    Out.ar(out, EurorackDrumMap.ar(clock, reset, x, y, kick, snare, hat, chaos, mode, length1, length2, length3, resolution, output_clock, gate_mode, tempo, swing));
})
