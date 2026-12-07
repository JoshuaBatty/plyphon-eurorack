SynthDef("eurorack.ripples", {
    |input_signal=0, input_cv=0, frequency=800, resonance=0.25, level=1, out=0, input_pitch=(-1),
    input_fm=(-1), fm_depth=0, input_res=(-1), input_gain=(-1), input_drive=(-1), drive=1, slope=1|
    var jack = { |bus| In.ar(bus.max(0)) * (bus >= 0) };
    var octaves = jack.value(input_cv) + (jack.value(input_pitch) * 5) + (jack.value(input_fm) * fm_depth * 5);
    var hz = (2 ** octaves.clip(-12,12)) * frequency;
    var signal = In.ar(input_signal) + (jack.value(input_drive) * drive).tanh;
    var gain = Select.ar(input_gain >= 0, [DC.ar(1.4), jack.value(input_gain)]) * level;
    var taps = EurorackRipples.ar(signal, hz, jack.value(input_res) + resonance, gain, slope);
    Out.ar(out, taps ++ [Select.ar(slope, [taps[0], taps[5]])]);
})
