SynthDef("eurorack.plaits", { |frequency=220, harmonics=0.4, timbre=0.35, morph=0.5, out=0|
    Out.ar(out, EurorackFmVoice.ar(frequency,harmonics,timbre,morph) * 0.35);
})
