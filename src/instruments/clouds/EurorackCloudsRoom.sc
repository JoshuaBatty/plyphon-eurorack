EurorackCloudsRoom : MultiOutUGen {
    *ar { |left,right,enabled,freeze,reverb,feedback|
        ^this.multiNew('audio',left,right,enabled,freeze,reverb,feedback)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
