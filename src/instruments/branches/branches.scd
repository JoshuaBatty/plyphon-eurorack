SynthDef("eurorack.branches", { |input_gate_a=0, input_gate_b=0, bias_a=0.5, bias_b=0.5, toggle=0, latch=0, out=0, toggle_b=0, latch_b=0, input_bias_a=(-1), input_bias_b=(-1), gate_b_source=0|
    var gateA = In.ar(input_gate_a, 1);
    var gateB = Select.ar((input_gate_b < 0).max(gate_b_source), [In.ar(input_gate_b, 1), gateA]);
    var biasA = bias_a + (In.ar(input_bias_a, 1) * (input_bias_a >= 0));
    var biasB = bias_b + (In.ar(input_bias_b, 1) * (input_bias_b >= 0));
    var toggleB = Select.kr(toggle_b, [toggle, 0, 1]);
    var latchB = Select.kr(latch_b, [latch, 0, 1]);
    Out.ar(out, EurorackBranches.ar(gateA, gateB, biasA, biasB, toggle, latch, toggleB, latchB));
})
