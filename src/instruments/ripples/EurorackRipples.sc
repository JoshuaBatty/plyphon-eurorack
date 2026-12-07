EurorackRipples : MultiOutUGen {
    *ar { |signal, freq, res, gain, slope|
        ^this.multiNew('audio', signal, freq, res, gain, slope)
    }
    init { |...args| inputs = args; ^this.initOutputs(7, rate) }
}
