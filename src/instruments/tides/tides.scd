SynthDef("eurorack.tides", { |input_trigger=0, frequency=2, slope=0.5, shape=0.5, smoothness=0.5, mode=0, out=0, output_stage=0, function=0, input_clock=(-1), clock_ratio=0, range=0|
    var trigger = In.ar(input_trigger, 1);
    var edge = Trig1.ar(HPZ1.ar(trigger>0).max(0),SampleDur.ir);
    var phase = Select.ar(mode,[Phasor.ar(edge,frequency*SampleDur.ir,0,1),Sweep.ar(edge,frequency).clip(0,1)]);
    var tri = (phase/slope).min((1-phase)/(1-slope)).clip(0,1);
    var curve = tri.pow(2 ** ((0.5-shape)*4));
    var folded = (curve*(1+((smoothness-0.5).max(0)*8))).fold(0,1);
    var value = LPF.ar(folded,(frequency*(2 ** (smoothness*20+1))).clip(10,SampleRate.ir*0.45));
    var original = EurorackTidesOutput.ar(curve,(curve*2)-1,frequency,slope,shape,smoothness,output_stage);
    var native = EurorackTidesGenerator.ar(trigger,In.ar(input_clock.max(0)),frequency,slope,shape,smoothness,function,input_clock>=0,clock_ratio,range);
    var classic = [Select.ar(output_stage,[value,original[0]]), Select.ar(output_stage,[(value*2)-1,original[1]]), (phase>=slope)*(phase<1), phase<slope];
    Out.ar(out, Array.fill(4,{ |i| Select.ar(function>0,[classic[i],native[i]]) }));
})
