EurorackTides2Generator : MultiOutUGen {
    *ar { |gate, clock, frequency, slope, shape, shift, smoothness, function, output, range, sync, ratio|
        ^this.multiNew('audio',gate,clock,frequency,slope,shape,shift,smoothness,function,output,range,sync,ratio)
    }
    init { |...args| inputs = args; ^this.initOutputs(4,rate) }
}
