EurorackBeadsSynth : MultiOutUGen {
    *ar { |left, right, enabled, bank, quality, pitch, time, drift, freeze, mix, reverb|
        ^this.multiNew('audio',left,right,enabled,bank,quality,pitch,time,drift,freeze,mix,reverb)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
