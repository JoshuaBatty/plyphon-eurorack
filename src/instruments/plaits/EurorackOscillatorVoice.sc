EurorackOscillatorVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph, model, gate=0, mode=0, decay=0.5, colour=0,speechProsody=0,speechSpeed=0,pitchDepth=0,timbreDepth=0,morphDepth=0|
        ^this.multiNew('audio',freq,harmonics,timbre,morph,model,gate,mode,decay,colour,speechProsody,speechSpeed,pitchDepth,timbreDepth,morphDepth)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
