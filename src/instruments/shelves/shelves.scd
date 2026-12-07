SynthDef("eurorack.shelves", { |input_signal=0, low=90, low_gain=0, mid1=400, gain1=0, q1=1, mid2=2300, gain2=0, q2=1, high=8000, high_gain=0, out=0|
    var signal = In.ar(input_signal, 1);
    var cap = SampleRate.ir * 0.45;
    var lowShelf = BLowShelf.ar(signal, low.min(cap), 1, low_gain);
    var peak1 = BPeakEQ.ar(lowShelf, mid1.min(cap), q1.reciprocal, gain1);
    var peak2 = BPeakEQ.ar(peak1, mid2.min(cap), q2.reciprocal, gain2);
    Out.ar(out, BHiShelf.ar(peak2, high.min(cap), 1, high_gain));
})
