EurorackFramesLfo : MultiOutUGen {
    *ar { |frame, shape, shapeSpread, spread, coupling, mode|
        ^this.multiNew('audio', frame, shape, shapeSpread, spread, coupling, mode)
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
