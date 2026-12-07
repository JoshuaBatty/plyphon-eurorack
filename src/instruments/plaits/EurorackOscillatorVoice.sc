EurorackOscillatorVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph, model| ^this.multiNew('audio',freq,harmonics,timbre,morph,model) }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
