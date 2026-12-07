EurorackBeadsSynth : MultiOutUGen {
    *ar { |left, right, enabled, bank, quality, pitch, time, drift, freeze, mix, reverb, seed, mode=0, density=0, size=0.15, shape=0.6, scatter=0, sync=0, mono=0|
        var ports = ['audio',left,right,enabled,bank,quality,pitch,time,drift,freeze,mix,reverb];
        ^this.multiNewList(if(seed.isNil, { ports }, { ports ++ [seed,mode,density,size,shape,scatter,sync,mono] }))
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
