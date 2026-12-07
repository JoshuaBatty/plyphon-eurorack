SynthDef("eurorack.warps", { |input_carrier=0, input_modulator=0, algorithm=0, timbre=0.5, internal=0, frequency=110, out=0, crossmod= -1|
    var carrier = In.ar(input_carrier, 1);
    var modulator = In.ar(input_modulator, 1);
    var a = Select.ar(internal,[carrier,SinOsc.ar(frequency),Saw.ar(frequency)]);
    var b = modulator;
    var vocoder = Mix.fill(10,{ |i|
        var f = 100 * (1.52 ** i);
        BPF.ar(a,f,0.28) * Amplitude.ar(BPF.ar(b,f,0.28),0.003,0.018+(timbre*0.09))
    }) * 8;
    var modes = [XFade2.ar(a,b,timbre*2-1),((a+b)*(1+(timbre*5))).fold2(1),a*b*(1+(timbre*2)),(a>(b*(0.1+timbre)))*2-1,vocoder];
    var processed = EurorackCrossMod.ar(b, a, crossmod, timbre, SelectX.ar(algorithm,modes));
    Out.ar(out, [processed,a]);
})
