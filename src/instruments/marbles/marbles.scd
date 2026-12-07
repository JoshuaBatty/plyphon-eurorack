SynthDef("eurorack.marbles", { |input_clock=0, rate=0, bias=0.5, spread=0.8, memory=0.5, length=8, seed=1, out=0, model=0, jitter=0, width=0.5, width_variation=0, clock_ratio=4, input_reset=(-1), clock_range=1,
    xy_mode=0, clock_x=0, input_x_clock=(-1), bias_x=0.5, steps_x=0.5, range_x=2, deja_vu_x=0, register_x=0,
    register_note=0, input_register=(-1), scale=0, spread_y=0.5, bias_y=0.5, steps_y=0, range_y=2, ratio_y=6, xy_units=0, out_y=(-1),
    scale_edit=0, learn_note=0, input_learn_note=(-1), learn_gate=0, input_learn_gate=(-1)|
    var clock = In.ar(input_clock, 1);
    var reset = In.ar(input_reset, 1) * (input_reset >= 0);
    var pulse = (clock + (Trig1.ar(Impulse.ar(rate.max(0.001)), 0.004) * (rate > 0))) > 0;
    var choice = EurorackSequence.ar(pulse, memory, length, seed) < bias;
    var original = [pulse * choice, pulse, pulse * (1 - choice)];
    var firmware = EurorackTRamps.ar(clock, rate, bias, memory, length, seed, model, jitter, width, width_variation, clock_ratio, reset, clock_range, xy_mode);
    var gates = Array.fill(3, { |i| Select.ar((model + xy_mode) > 0, [original[i], firmware[i]]) });
    var cv = Array.fill(3, { |i|
        var sample = EurorackSequence.ar(gates[1], memory, length, seed + ((i + 1) * 1009));
        ((sample - 0.5) * spread + bias).clip(0, 1)
    });
    var xClock = Select.ar(input_x_clock >= 0, [clock, In.ar(input_x_clock)]);
    var note = register_note + (In.ar(input_register) * (input_register >= 0));
    var xMemory = Select.kr(deja_vu_x, [0, memory, 0.5]);
    var learnNote = learn_note + (In.ar(input_learn_note) * (input_learn_note >= 0));
    var learnGate = learn_gate + (In.ar(input_learn_gate) * (input_learn_gate >= 0));
    var xy = EurorackXYGenerator.ar(firmware[3], firmware[4], firmware[5], firmware[6], xClock, reset, note,
        xy_mode, seed, clock_x, register_x, spread, bias_x, steps_x, range_x, xMemory, length, scale,
        spread_y, bias_y, steps_y, range_y, ratio_y, xy_units, scale_edit, learnNote, learnGate);
    var yBus = Select.kr((xy_mode > 0) * (out_y >= 0), [NumAudioBuses.ir, out_y]);
    Out.ar(out, gates ++ Array.fill(3, { |i| Select.ar(xy_mode > 0, [cv[i], xy[i]]) }));
    Out.ar(yBus, xy[3]);
})
