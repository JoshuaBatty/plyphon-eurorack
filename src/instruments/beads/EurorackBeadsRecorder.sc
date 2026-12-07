EurorackBeadsRecorder : MultiOutUGen {
    *ar { |left,right,gate,quality,mono,freeze,time,size,density,pitch,shape,scatter,reverse,feedback,reverb,mix,seedMode,seedSync,seedMono,clock,bandwidth|
        var ports = ['audio',left,right,gate,quality,mono,freeze,time,size,density,pitch,shape,scatter,reverse,feedback,reverb,mix,seedMode,seedSync,seedMono];
        ^this.multiNewList(if(clock.isNil and: {bandwidth.isNil}, {ports}, {ports ++ [clock ? 0, bandwidth ? 0.5]}))
    }
    init { |...args| inputs=args; ^this.initOutputs(2,rate) }
}
