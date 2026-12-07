EurorackResonatorVoice : MultiOutUGen {
    *ar { |excitation, strum, frequency, structure, brightness, damping, position, model|
        ^this.multiNew('audio', excitation, strum, frequency, structure, brightness, damping, position, model)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
