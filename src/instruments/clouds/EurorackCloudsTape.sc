EurorackCloudsTape : MultiOutUGen {
    *ar { |left,right,trigger,quality,freeze,position,size,density,pitch,texture,spread,playback,feedback|
        ^this.multiNew('audio',left,right,trigger,quality,freeze,position,size,density,pitch,texture,spread,playback,feedback)
    }
    init { |...args| inputs=args; ^this.initOutputs(2,rate) }
}
