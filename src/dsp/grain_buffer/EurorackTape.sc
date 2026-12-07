EurorackTape : MultiOutUGen {
    *ar { |left, right, trigger, freeze, position, seconds, density, semitones, shape, spread, feedback, reverse, oscillator, beads, playback, waveBank, waveQuality, recordOnly|
        var ports = ['audio',left,right,trigger,freeze,position,seconds,density,semitones,shape,spread,feedback,reverse,oscillator,beads];
        if(recordOnly.notNil, { ^this.multiNewList(ports ++ [playback ? 0, waveBank ? 0, waveQuality ? 3, recordOnly]) });
        if(waveBank.notNil or: { waveQuality.notNil }, { ^this.multiNewList(ports ++ [playback ? 0, waveBank ? 0, waveQuality ? 3]) });
        ^this.multiNewList(if(playback.isNil, { ports }, { ports ++ [playback] }))
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
