SynthDef("eurorack.streams", { |input_a=0, input_b=0, input_excite_a=0, input_excite_b=0, mode=0, level=0.5, attack=0.005, release=0.1, threshold=0.25, ratio=4, out=0, amount=0.25,
    shape=0.5, mode_b=(-1), shape_b=(-1), amount_b=(-1), monitor=0, link_times=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var excite_a = In.ar(input_excite_a, 1);
    var excite_b = In.ar(input_excite_b, 1);
    var secondShape = Select.kr(shape_b >= 0, [shape, shape_b]);
    var linkedDecay = Select.kr(link_times, [-1, secondShape]);
    var channel = { |sig,side,selection,shapeKnob,amountKnob,index|
        var envelope = Amplitude.ar(side,attack,release).max(0.0001);
        var gain = (envelope/threshold).max(1).pow(ratio.reciprocal-1);
        var streams = EurorackStreamsGain.ar(sig,side,Select.kr(selection >= 5,[selection,0]),threshold,amountKnob);
        var existing = sig * Select.ar(selection.clip(0,4),[(side+level).clip(0,1),envelope,gain,streams,streams]);
        var attackShape = Select.kr(link_times * (selection >= 5) * (selection <= 8),[shapeKnob,shape]);
        var control = EurorackStreamsProcessor.ar(side,selection,attackShape,amountKnob,index,sig,linkedDecay);
        Select.ar(selection >= 5,[existing,Select.ar(monitor,[control[2],control[0],control[1]])])
    };
    Out.ar(out, [channel.value(a,excite_a,mode,shape,amount,0),
        channel.value(b,excite_b,Select.kr(mode_b >= 0,[mode,mode_b]),
            secondShape,Select.kr(amount_b >= 0,[amount,amount_b]),1)]);
})
