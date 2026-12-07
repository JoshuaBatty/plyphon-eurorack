SynthDef("eurorack.tides2", { |input_reset=0, frequency=1, slope=0.5, shape=0.5, shift=0.5, mode=0, out=0, function=0, output_mode=0, range=0, smoothness=0.5, input_clock=(-1), clock_gate=0, clock_ratio=9|
    var reset = In.ar(input_reset, 1);
    var edge = Trig1.ar(HPZ1.ar(reset>0).max(0),SampleDur.ir);
    var original = EurorackTides2Ramps.ar(reset,frequency,shift,mode);
    var lanes = Array.fill(4, { |i|
        var ratio = Select.kr(mode,[1,1+(i*shift),1]);
        var classic = (Phasor.ar(edge,frequency*ratio*SampleDur.ir,0,1) + Select.kr(mode,[shift*i/4,0,0])).wrap(0,1);
        var phase = Select.ar(mode>=3,[classic,original[i]]);
        var tri = (phase/slope).min((1-phase)/(1-slope)).clip(0,1);
        tri.pow(2 ** ((0.5-shape)*4)) * Select.kr(mode,[1,1,1-(shift*i/3),1,1])
    });
    var native = EurorackTides2Generator.ar(reset,In.ar(input_clock.max(0)),frequency,slope,shape,shift,smoothness,function,output_mode,range,(input_clock>=0)*(1+clock_gate),clock_ratio);
    Out.ar(out, Array.fill(4, { |i| Select.ar(function>0,[lanes[i],native[i]]) }));
})
