SynthDef("eurorack.braids", { |input_sync=0, frequency=110, timbre=0.25, color=0.25, model=0, out=0|
    var sync = In.ar(input_sync, 1);
    Out.ar(out, EurorackWavetable.ar(frequency,timbre,color,model,sync) * 0.35);
})
