EurorackResonatorVoice : MultiOutUGen {
    *ar { |excitation, strum, frequency, structure, brightness, damping, position, model, sympathetic_exciter=1|
        ^this.multiNew('audio', excitation, strum, frequency, structure, brightness, damping, position, model, sympathetic_exciter)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
