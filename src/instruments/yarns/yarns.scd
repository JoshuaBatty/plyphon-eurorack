SynthDef("eurorack.yarns", { |input_gate_a=0, input_gate_b=0, input_gate_c=0, input_gate_d=0, note_a=60, note_b=64, note_c=67, note_d=72, reference=60, bend=0, glide=0, out=0,
    mode_a=0, mode_b=0, mode_c=0, mode_d=0, adaptive_tuning=0,
    input_clock=(-1), input_reset=(-1), playback=0, clock_division=7, gate_ticks=3, arp_octaves=1, arp_direction=0, arp_pattern=0, euclidean_length=0, euclidean_fill=1, euclidean_rotate=0,
    phrase_buffer=(-1), record_mode=0, input_record_rest=(-1), input_record_tie=(-1), record_slide=0, record_velocity=100, phrase_velocity_b=0|
    var notes = [note_a,note_b,note_c,note_d];
    var held = [input_gate_a,input_gate_b,input_gate_c,input_gate_d].collect { |bus| In.ar(bus,1) > 0 };
    var jack = { |bus| In.ar(bus.max(0)) * (bus >= 0) };
    var part = EurorackYarnsPart.ar(notes,held,jack.value(input_clock),jack.value(input_reset),playback,clock_division,gate_ticks,arp_octaves,arp_direction,arp_pattern,euclidean_length,euclidean_fill,euclidean_rotate,
        phrase_buffer,record_mode,jack.value(input_record_rest),jack.value(input_record_tie),record_slide,record_velocity);
    var gates = part[4..7], modes = [mode_a,mode_b,mode_c,mode_d];
    var tuned = EurorackYarnsTuning.ar(part[0..3],gates,adaptive_tuning);
    var played = (playback + adaptive_tuning) > 0;
    var voices = notes.collect { |note, i|
        var directCV = K2A.ar(Lag.kr((note+bend-reference)/12,glide));
        var pitch = Lag.ar(tuned[i]+bend,glide);
        var cv = Select.ar(played,[directCV,(pitch-reference)/12]);
        EurorackYarnsVoice.ar(cv,Lag.kr(note+bend,glide),gates[i],modes[i],pitch,played)
    };
    voices[1] = Select.ar(playback > 1,[voices[1],part[1] * (phrase_velocity_b/127)]);
    Out.ar(out, [voices,gates].flop.flat);
})
