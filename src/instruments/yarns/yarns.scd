SynthDef("eurorack.yarns", { |input_gate_a=0, input_gate_b=0, input_gate_c=0, input_gate_d=0, note_a=60, note_b=64, note_c=67, note_d=72, reference=60, bend=0, glide=0, out=0,
    mode_a=0, mode_b=0, mode_c=0, mode_d=0|
    var gate_a = In.ar(input_gate_a, 1);
    var gate_b = In.ar(input_gate_b, 1);
    var gate_c = In.ar(input_gate_c, 1);
    var gate_d = In.ar(input_gate_d, 1);
    var gates = [gate_a>0,gate_b>0,gate_c>0,gate_d>0];
    var modes = [mode_a,mode_b,mode_c,mode_d];
    var voices = [note_a,note_b,note_c,note_d].collect { |note, i|
        var pitch = K2A.ar(Lag.kr((note+bend-reference)/12,glide));
        EurorackYarnsVoice.ar(pitch, Lag.kr(note+bend,glide), gates[i], modes[i])
    };
    Out.ar(out, [voices,gates].flop.flat);
})
