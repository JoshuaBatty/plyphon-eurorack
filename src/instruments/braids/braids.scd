SynthDef("eurorack.braids", { |input_sync=0, frequency=110, timbre=0.25, color=0.25, model=0, out=0, input_strike=(-1)|
    var sync = In.ar(input_sync, 1);
    var strike = In.ar(input_strike.max(0), 1) * (input_strike >= 0);
    Out.ar(out, EurorackWavetable.ar(frequency,timbre,color,model,sync,strike) * 0.35);
})
