EurorackTape : MultiOutUGen {
    *ar { |left, right, trigger, freeze, position, seconds, density, semitones, shape, spread, feedback, reverse, oscillator, beads, playback|
        var ports = ['audio',left,right,trigger,freeze,position,seconds,density,semitones,shape,spread,feedback,reverse,oscillator,beads];
        ^this.multiNewList(if(playback.isNil, { ports }, { ports ++ [playback] }))
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
