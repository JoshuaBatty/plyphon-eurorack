EurorackWavetable : UGen {
    *ar { |freq, timbre, color, map, sync| ^this.multiNew('audio',freq,timbre,color,map,sync) }
}
