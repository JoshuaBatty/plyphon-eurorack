SynthDef("eurorack.ripples", { |input_signal=0, input_cv=0, frequency=800, resonance=0.25, level=1, out=0|
    var signal = In.ar(input_signal, 1);
    var cv = In.ar(input_cv, 1);
    var f = (frequency * (2 ** cv.clip(-10,10))).clip(10, SampleRate.ir * 0.45);
    var rq = (1 - (resonance * 0.98)).max(0.02);
    var lp = RLPF.ar(signal,f,rq), lp4 = RLPF.ar(lp,f,rq);
    Out.ar(out, [BPF.ar(signal,f,rq), lp, lp4, lp4 * level]);
})
