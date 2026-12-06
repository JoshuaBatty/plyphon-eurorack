EurorackWavetable : UGen {
    *ar { |freq, timbre, color, map, sync| ^this.multiNew('audio',freq,timbre,color,map,sync) }
}
EurorackFmVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph| ^this.multiNew('audio',freq,harmonics,timbre,morph) }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
