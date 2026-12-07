EurorackFrameCurves : MultiOutUGen {
    *kr { |frame, start, end, curves, linear, frameBuffer = -1|
        ^this.multiNewList(['control', frame] ++ start ++ end ++ curves ++ linear ++ [frameBuffer])
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
