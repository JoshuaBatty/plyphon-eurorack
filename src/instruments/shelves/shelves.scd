SynthDef("eurorack.shelves", {
    |input_signal=0, low=90, low_gain=0, mid1=400, gain1=0, q1=1, mid2=2300, gain2=0, q2=1,
    high=8000, high_gain=0, out=0, input_frequency=(-1), input_gain=(-1),
    input_low_freq=(-1), input_mid1_freq=(-1), input_mid2_freq=(-1), input_high_freq=(-1),
    input_low_gain=(-1), input_mid1_gain=(-1), input_mid2_gain=(-1), input_high_gain=(-1),
    input_q1=(-1), input_q2=(-1), pad=0|
    var jack = { |bus| In.ar(bus.max(0)) * (bus >= 0) };
    var globalFreq = jack.value(input_frequency), globalGain = jack.value(input_gain);
    var freq = { |knob, bus| knob * (2 ** ((jack.value(bus) + globalFreq) * 5).clip(-12, 12)) };
    var gain = { |knob, bus| (jack.value(bus) + globalGain) * 15 + knob };
    var q = { |knob, bus| knob * (2 ** (jack.value(bus) * 5).clip(-8, 8)) };
    var signal = In.ar(input_signal) * Select.kr(pad, [1, 0.5]);
    Out.ar(out, EurorackShelves.ar(signal,
        freq.value(low,input_low_freq), freq.value(mid1,input_mid1_freq), freq.value(mid2,input_mid2_freq), freq.value(high,input_high_freq),
        gain.value(low_gain,input_low_gain), gain.value(gain1,input_mid1_gain), gain.value(gain2,input_mid2_gain), gain.value(high_gain,input_high_gain),
        q.value(q1,input_q1), q.value(q2,input_q2)));
})
