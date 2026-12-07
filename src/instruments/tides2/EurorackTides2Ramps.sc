EurorackTides2Ramps : MultiOutUGen {
    *ar { |reset, frequency, shift, mode|
        ^this.multiNew('audio', reset, frequency, shift, mode)
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
