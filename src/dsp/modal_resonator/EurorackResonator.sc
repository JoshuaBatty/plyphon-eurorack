EurorackResonator : MultiOutUGen {
    *ar { |input, strum, freq=220, structure=0.25, brightness=0.5, damping=0.3, position=0.25|
        ^this.multiNew('audio', input, strum, freq, structure, brightness, damping, position)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
