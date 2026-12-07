SynthDef("eurorack.plaits", { |frequency=220, harmonics=0.4, timbre=0.35, morph=0.5, out=0, model=0,
    input_lpg=(-1), lpg_mode=0, decay=0.5, lpg_colour=0, speech_prosody=0, speech_speed=0, pitch_modulation=0, timbre_modulation=0, morph_modulation=0, resource_buffer=(-1), resource_revision=0, input_level=(-1),
    input_pitch=(-1), input_timbre=(-1), input_morph=(-1)|
    var gate = In.ar(input_lpg.max(0), 1) * (input_lpg >= 0);
    var level = In.ar(input_level.max(0), 1);
    Out.ar(out, EurorackOscillatorVoice.ar(frequency,harmonics,timbre,morph,model,gate,lpg_mode,decay,lpg_colour,speech_prosody,speech_speed,pitch_modulation,timbre_modulation,morph_modulation,resource_buffer,resource_revision,level,input_level >= 0,
        In.ar(input_pitch.max(0)), In.ar(input_timbre.max(0)), In.ar(input_morph.max(0)),
        input_pitch >= 0, input_timbre >= 0, input_morph >= 0) * 0.35);
})
