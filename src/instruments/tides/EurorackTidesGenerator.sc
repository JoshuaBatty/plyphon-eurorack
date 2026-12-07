EurorackTidesGenerator : MultiOutUGen {
    *ar { |gate, clock, frequency, slope, shape, smoothness, function, sync, ratio, range=0|
        ^this.multiNew('audio',gate,clock,frequency,slope,shape,smoothness,function,sync,ratio,range)
    }
    init { |...args| inputs = args; ^this.initOutputs(4,rate) }
}
