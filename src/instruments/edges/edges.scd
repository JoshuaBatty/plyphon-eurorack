SynthDef("eurorack.edges", { |freq_a=110, freq_b=165, freq_c=220, freq_d=330, width_a=0.5, width_b=0.25, width_c=0.125, wave=1, out=0, sine_crush=0|
    var tri = LFTri.ar(freq_d);
    var fourth = Select.ar(wave,[tri,(tri*7.5).round/7.5,LFNoise0.ar(freq_d),SinOsc.ar(freq_d),EurorackEdgesNoise.ar(freq_d,wave,sine_crush)]);
    Out.ar(out, [Pulse.ar(freq_a,width_a),Pulse.ar(freq_b,width_b),Pulse.ar(freq_c,width_c),fourth] * 0.2);
})
