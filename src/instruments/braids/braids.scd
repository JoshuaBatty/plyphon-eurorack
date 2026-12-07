SynthDef("eurorack.braids", { |input_sync=0, frequency=110, timbre=0.25, color=0.25, model=0, out=0, input_strike=(-1),
    ad_attack=0, ad_decay=5, ad_vca=0, ad_pitch=0, ad_timbre=0, ad_color=0, drift=0, scale=0, root=0, signature=0, signature_seed=8644, sample_rate=6, resolution=6|
    var sync = In.ar(input_sync, 1);
    var strike = In.ar(input_strike.max(0), 1) * (input_strike >= 0);
    Out.ar(out, EurorackWavetable.ar(frequency,timbre,color,model,sync,strike,
        ad_attack, ad_decay, ad_vca, ad_pitch, ad_timbre, ad_color, drift, scale, root, signature, signature_seed, sample_rate, resolution) * 0.35);
})
