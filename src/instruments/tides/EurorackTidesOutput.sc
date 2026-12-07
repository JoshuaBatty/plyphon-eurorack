EurorackTidesOutput : MultiOutUGen {
    *ar { |uni, bi, frequency, slope, shape, smoothness, enabled=1|
        ^this.multiNew('audio', uni, bi, frequency, slope, shape, smoothness, enabled)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
