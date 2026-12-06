SynthDef("eurorack.yarns", { |input_gate_a=0, input_gate_b=0, input_gate_c=0, input_gate_d=0, note_a=60, note_b=64, note_c=67, note_d=72, reference=60, bend=0, glide=0, out=0|
    var gate_a = In.ar(input_gate_a, 1);
    var gate_b = In.ar(input_gate_b, 1);
    var gate_c = In.ar(input_gate_c, 1);
    var gate_d = In.ar(input_gate_d, 1);
    var pitches = [note_a,note_b,note_c,note_d].collect { |note| K2A.ar(Lag.kr((note+bend-reference)/12,glide)) };
    Out.ar(out, [pitches,[gate_a>0,gate_b>0,gate_c>0,gate_d>0]].flop.flat);
})
