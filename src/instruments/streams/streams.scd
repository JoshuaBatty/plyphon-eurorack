SynthDef("eurorack.streams", { |input_a=0, input_b=0, input_excite_a=0, input_excite_b=0, mode=0, level=0.5, attack=0.005, release=0.1, threshold=0.25, ratio=4, out=0, amount=0.25|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var excite_a = In.ar(input_excite_a, 1);
    var excite_b = In.ar(input_excite_b, 1);
    var channel = { |sig,side|
        var envelope = Amplitude.ar(side,attack,release).max(0.0001);
        var gain = (envelope/threshold).max(1).pow(ratio.reciprocal-1);
        var streams = EurorackStreamsGain.ar(sig,side,mode,threshold,amount);
        sig * Select.ar(mode,[(side+level).clip(0,1),envelope,gain,streams,streams])
    };
    Out.ar(out, [channel.value(a,excite_a),channel.value(b,excite_b)]);
})
