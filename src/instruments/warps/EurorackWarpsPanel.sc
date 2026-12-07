EurorackWarpsPanel : MultiOutUGen {
    *ar { |carrier,modulator,algorithm,timbre,shape,frequency,drive1,drive2|
        ^this.multiNew('audio',carrier,modulator,algorithm,timbre,shape,frequency,drive1,drive2)
    }
    init { |...args| inputs=args; ^this.initOutputs(2,rate) }
}
