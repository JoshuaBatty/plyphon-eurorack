SynthDef("eurorack.marbles", { |input_clock=0, rate=0, bias=0.5, spread=0.8, memory=0.5, length=8, seed=1, out=0|
    var clock = In.ar(input_clock, 1);
    var pulse = (clock+(Trig1.ar(Impulse.ar(rate.max(0.001)),0.004)*(rate>0)))>0;
    var values = Array.fill(4,{ |i| EurorackSequence.ar(pulse,memory,length,seed+(i*1009)) });
    var choice = values[0] < bias;
    Out.ar(out, [pulse*choice,pulse,pulse*(1-choice)] ++ (values.copyRange(1,3).collect { |v| ((v-0.5)*spread + bias).clip(0,1) }));
})
