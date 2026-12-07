SynthDef("eurorack.plaits", { |frequency=220, harmonics=0.4, timbre=0.35, morph=0.5, out=0, model=0|
    Out.ar(out, EurorackOscillatorVoice.ar(frequency,harmonics,timbre,morph,model) * 0.35);
})
