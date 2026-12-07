EurorackBeadsRecorder : MultiOutUGen {
    *ar { |left,right,gate,quality,mono,freeze,time,size,density,pitch,shape,scatter,reverse,feedback,reverb,mix,seedMode,seedSync,seedMono|
        ^this.multiNew('audio',left,right,gate,quality,mono,freeze,time,size,density,pitch,shape,scatter,reverse,feedback,reverb,mix,seedMode,seedSync,seedMono)
    }
    init { |...args| inputs=args; ^this.initOutputs(2,rate) }
}
