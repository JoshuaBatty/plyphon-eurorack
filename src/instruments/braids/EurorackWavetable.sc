EurorackWavetable : UGen {
    *ar { |freq, timbre, color, map, sync, strike=0,
        ad_attack=0, ad_decay=5, ad_vca=0, ad_pitch=0, ad_timbre=0, ad_color=0, drift=0, scale=0, root=0, signature=0, signature_seed=8644, sample_rate=6, resolution=6| ^this.multiNew('audio',freq,timbre,color,map,sync,strike,
            ad_attack, ad_decay, ad_vca, ad_pitch, ad_timbre, ad_color, drift, scale, root, signature, signature_seed, sample_rate, resolution) }
}
