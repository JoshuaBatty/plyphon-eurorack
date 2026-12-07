EurorackOscillatorVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph, model, gate=0, mode=0, decay=0.5, colour=0|
        ^this.multiNew('audio',freq,harmonics,timbre,morph,model,gate,mode,decay,colour)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
