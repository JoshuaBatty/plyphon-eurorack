EurorackFmVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph| ^this.multiNew('audio',freq,harmonics,timbre,morph) }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
