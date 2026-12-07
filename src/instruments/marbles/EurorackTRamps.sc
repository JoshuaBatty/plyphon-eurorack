EurorackTRamps : MultiOutUGen {
    *ar { |clock, rateHz, bias, memory, length, seed, model, jitter, width, widthVariation, clockRatio, reset, range, xyEnabled|
        ^this.multiNew('audio', clock, rateHz, bias, memory, length, seed, model, jitter, width, widthVariation, clockRatio, reset, range, xyEnabled)
    }
    init { |...args| inputs = args; ^this.initOutputs(7, rate) }
}
