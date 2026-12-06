SynthDef("eurorack.blades", { |input_a=0, input_b=0, freq_a=600, freq_b=1200, mode_a=0, mode_b=0, drive_a=0, drive_b=0, resonance=0.2, routing=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var filter = { |src, hz, drive, mode|
        var driven = src * (1 + (drive*7));
        var folded = XFade2.ar(driven.tanh, driven.fold2(1), drive*2-1);
        var f = hz.min(SampleRate.ir*0.45), rq = 1-(resonance*0.96);
        SelectX.ar(mode*2, [RLPF.ar(folded,f,rq), BPF.ar(folded,f,rq), RHPF.ar(folded,f,rq)])
    };
    var first = filter.value(a,freq_a,drive_a,mode_a);
    var second = filter.value((b*(1-routing)) + (first*routing),freq_b,drive_b,mode_b);
    Out.ar(out, [first, second]);
})
