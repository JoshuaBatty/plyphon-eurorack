EurorackWavetable : UGen {
    *ar { |freq, timbre, color, map, sync, strike=0| ^this.multiNew('audio',freq,timbre,color,map,sync,strike) }
}
