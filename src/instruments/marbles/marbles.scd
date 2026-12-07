SynthDef("eurorack.marbles", { |input_clock=0, rate=0, bias=0.5, spread=0.8, memory=0.5, length=8, seed=1, out=0, model=0, jitter=0, width=0.5, width_variation=0, clock_ratio=4, input_reset=(-1), clock_range=1|
    var clock = In.ar(input_clock, 1);
    var reset = In.ar(input_reset, 1) * (input_reset >= 0);
    var pulse = (clock + (Trig1.ar(Impulse.ar(rate.max(0.001)), 0.004) * (rate > 0))) > 0;
    var choice = EurorackSequence.ar(pulse, memory, length, seed) < bias;
    var original = [pulse * choice, pulse, pulse * (1 - choice)];
    var firmware = EurorackTGenerator.ar(clock, rate, bias, memory, length, seed, model, jitter, width, width_variation, clock_ratio, reset, clock_range);
    var gates = Array.fill(3, { |i| Select.ar(model > 0, [original[i], firmware[i]]) });
    var cv = Array.fill(3, { |i|
        var sample = EurorackSequence.ar(gates[1], memory, length, seed + ((i + 1) * 1009));
        ((sample - 0.5) * spread + bias).clip(0, 1)
    });
    Out.ar(out, gates ++ cv);
})
