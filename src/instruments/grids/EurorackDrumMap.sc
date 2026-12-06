EurorackDrumMap : MultiOutUGen {
    *ar { |clock, reset, x, y, kick, snare, hat, chaos, mode, length1, length2, length3|
        ^this.multiNew('audio', clock, reset, x, y, kick, snare, hat, chaos, mode, length1, length2, length3)
    }
    init { |...args| inputs = args; ^this.initOutputs(6, rate) }
}
