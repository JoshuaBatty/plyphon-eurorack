EurorackDrumMap : MultiOutUGen {
    *ar { |clock, reset, x, y, kick, snare, hat, chaos, mode, length1, length2, length3, resolution=0, outputClock=0, gateMode=0, tempo=0, swing=0|
        ^this.multiNew('audio', clock, reset, x, y, kick, snare, hat, chaos, mode, length1, length2, length3, resolution, outputClock, gateMode, tempo, swing)
    }
    init { |...args| inputs = args; ^this.initOutputs(6, rate) }
}
