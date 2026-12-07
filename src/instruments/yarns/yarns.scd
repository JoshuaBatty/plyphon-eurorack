SynthDef("eurorack.yarns", { |input_gate_a=0, input_gate_b=0, input_gate_c=0, input_gate_d=0, note_a=60, note_b=64, note_c=67, note_d=72, reference=60, bend=0, glide=0, out=0,
    mode_a=0, mode_b=0, mode_c=0, mode_d=0, adaptive_tuning=0|
    var notes = [note_a,note_b,note_c,note_d];
    var gates = [input_gate_a,input_gate_b,input_gate_c,input_gate_d].collect { |bus| In.ar(bus,1) > 0 };
    var modes = [mode_a,mode_b,mode_c,mode_d];
    var tuned = EurorackYarnsTuning.ar(notes,gates,adaptive_tuning);
    var voices = notes.collect { |note, i|
        var directCV = K2A.ar(Lag.kr((note+bend-reference)/12,glide));
        var pitch = Lag.ar(tuned[i]+bend,glide);
        var cv = Select.ar(adaptive_tuning,[directCV,(pitch-reference)/12]);
        EurorackYarnsVoice.ar(cv,Lag.kr(note+bend,glide),gates[i],modes[i],pitch,adaptive_tuning)
    };
    Out.ar(out, [voices,gates].flop.flat);
})
