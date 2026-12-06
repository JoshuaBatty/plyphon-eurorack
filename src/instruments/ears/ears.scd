SynthDef("eurorack.ears", { |input_signal=0, gain_db=12, attack=0.005, release=0.1, threshold=0.1, out=0|
    var signal = In.ar(input_signal, 1);
    var amp = signal * gain_db.dbamp;
    var envelope = Amplitude.ar(amp, attack, release);
    Out.ar(out, [amp, envelope, envelope > threshold]);
})
