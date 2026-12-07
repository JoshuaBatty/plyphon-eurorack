EurorackTGenerator : MultiOutUGen {
    *ar { |clock, rateHz, bias, memory, length, seed, model, jitter, width, widthVariation, clockRatio, reset, range|
        ^this.multiNew('audio', clock, rateHz, bias, memory, length, seed, model, jitter, width, widthVariation, clockRatio, reset, range)
    }
    init { |...args| inputs = args; ^this.initOutputs(3, rate) }
}
