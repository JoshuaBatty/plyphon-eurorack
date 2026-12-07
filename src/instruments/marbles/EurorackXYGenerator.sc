EurorackXYGenerator : MultiOutUGen {
    *ar { |t1, t2, t3, tReset, xClock, xReset, note, mode, seed, clockSource, register, spread, bias, steps, range, memory, length, scale, ySpread, yBias, ySteps, yRange, yRatio, units|
        ^this.multiNew('audio', t1, t2, t3, tReset, xClock, xReset, note, mode, seed, clockSource, register, spread, bias, steps, range, memory, length, scale, ySpread, yBias, ySteps, yRange, yRatio, units)
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
