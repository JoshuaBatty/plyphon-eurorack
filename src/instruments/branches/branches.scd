SynthDef("eurorack.branches", { |input_gate_a=0, input_gate_b=0, bias_a=0.5, bias_b=0.5, toggle=0, latch=0, out=0|
    var gate_a = In.ar(input_gate_a, 1);
    var gate_b = In.ar(input_gate_b, 1);
    var route = { |gate,bias|
        var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
        var decision = TRand.ar(0,1,edge) < bias;
        var choice = Select.ar(toggle, [decision,ToggleFF.ar(edge*decision)]);
        var active = Select.ar(latch, [gate>0,SetResetFF.ar(edge,0)]);
        [active*(1-choice),active*choice]
    };
    Out.ar(out, route.value(gate_a,bias_a) ++ route.value(gate_b,bias_b));
})
