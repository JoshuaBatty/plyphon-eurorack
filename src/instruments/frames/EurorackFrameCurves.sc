EurorackFrameCurves : MultiOutUGen {
    *kr { |frame, start, end, curves, linear|
        ^this.multiNewList(['control', frame] ++ start ++ end ++ curves ++ linear)
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
