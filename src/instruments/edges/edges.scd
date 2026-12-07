SynthDef("eurorack.edges", { |freq_a=110, freq_b=165, freq_c=220, freq_d=330, width_a=0.5, width_b=0.25, width_c=0.125, wave=1, out=0, sine_crush=0,
    pulse_mode=0, input_gate_a=(-1), input_gate_b=(-1), input_gate_c=(-1), input_gate_d=(-1)|
    var gates = [input_gate_a,input_gate_b,input_gate_c,input_gate_d].collect { |bus|
        Select.ar(bus >= 0,[DC.ar(1),In.ar(bus.max(0)) > 0])
    };
    var tri = LFTri.ar(freq_d);
    var fourth = Select.ar(wave,[tri,(tri*7.5).round/7.5,LFNoise0.ar(freq_d),SinOsc.ar(freq_d),EurorackEdgesNoise.ar(freq_d,wave,sine_crush,gates[3])]);
    var classic = [Pulse.ar(freq_a,width_a),Pulse.ar(freq_b,width_b),Pulse.ar(freq_c,width_c)];
    var timers = EurorackEdgesTimers.ar(freq_a,freq_b,freq_c,width_a,width_b,width_c,pulse_mode);
    var voices = Array.fill(3,{ |i| Select.ar(pulse_mode >= 1,[classic[i],timers[i]]) });
    Out.ar(out, (voices ++ [fourth]) * 0.2 * gates);
})
