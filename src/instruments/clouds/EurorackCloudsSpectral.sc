EurorackCloudsSpectral : MultiOutUGen {
    *ar { |left,right,gate,enabled,freeze,position,size,density,pitch,texture,feedback|
        ^this.multiNew('audio',left,right,gate,enabled,freeze,position,size,density,pitch,texture,feedback)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
