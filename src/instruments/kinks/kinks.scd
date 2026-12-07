SynthDef("eurorack.kinks", { |input_signal=0, input_logic_a=0, input_logic_b=0, input_sample=0, input_clock=0, noise_source=1, out=0|
    var signal = In.ar(input_signal, 1);
    var logic_a = In.ar(input_logic_a, 1);
    var logic_b = In.ar(input_logic_b, 1);
    var sample = In.ar(input_sample, 1);
    var clock = In.ar(input_clock, 1);
    var noise = WhiteNoise.ar;
    Out.ar(out, [signal.neg, signal.max(0), signal.abs, logic_a.min(logic_b), logic_a.max(logic_b), noise, Latch.ar(Select.ar(noise_source, [sample, noise]),clock)]);
})
