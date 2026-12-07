EurorackTidesGenerator : MultiOutUGen {
    *ar { |gate, clock, frequency, slope, shape, smoothness, function, sync, ratio|
        ^this.multiNew('audio',gate,clock,frequency,slope,shape,smoothness,function,sync,ratio)
    }
    init { |...args| inputs = args; ^this.initOutputs(4,rate) }
}
