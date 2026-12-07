SynthDef("eurorack.rings", { |input_excitation=0, input_strum=0, frequency=220, structure=0.25, brightness=0.5, damping=0.3, position=0.25, out=0, model=0, sympathetic_exciter=1, polyphony=1, input_note= -1, string_synth_fx=4|
    var excitation = In.ar(input_excitation, 1);
    var strum = In.ar(input_strum, 1);
    var note = In.ar(input_note.max(0), 1);
    Out.ar(out, EurorackResonatorVoice.ar(excitation, strum, frequency, structure, brightness, damping, position, model, sympathetic_exciter, polyphony, note, input_note >= 0, string_synth_fx));
})
