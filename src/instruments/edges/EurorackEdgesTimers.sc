EurorackEdgesTimers : MultiOutUGen {
    *ar { |freqA, freqB, freqC, widthA, widthB, widthC, mode|
        ^this.multiNew('audio', freqA, freqB, freqC, widthA, widthB, widthC, mode)
    }
    init { |...args| inputs = args; ^this.initOutputs(3, rate) }
}
