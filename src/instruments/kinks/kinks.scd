SynthDef("eurorack.kinks", { |input_signal=0, input_logic_a=0, input_logic_b=0, input_sample=0, input_clock=0, noise_source=1, out=0|
    var signal = In.ar(input_signal, 1);
    var logicA = In.ar(input_logic_a.max(0)) * (input_logic_a >= 0);
    var logicB = In.ar(input_logic_b.max(0)) * (input_logic_b >= 0);
    var sample = In.ar(input_sample, 1);
    var clock = In.ar(input_clock, 1);
    var noise = (WhiteNoise.ar + WhiteNoise.ar + WhiteNoise.ar) * 0.36;
    var edge = (clock - Delay1.ar(clock)) * SampleRate.ir > 500;
    var held = Latch.ar(Select.ar(noise_source, [sample, noise]), edge);
    Out.ar(out, [signal.neg, signal.max(0), signal.abs, logicA.min(logicB), logicA.max(logicB), noise, held]);
})
