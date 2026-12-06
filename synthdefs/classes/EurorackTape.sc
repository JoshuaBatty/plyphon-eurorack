EurorackTape : MultiOutUGen {
    *ar { |left, right, trigger, freeze, position, seconds, density, semitones, shape, spread, feedback, reverse, oscillator, beads|
        ^this.multiNew('audio',left,right,trigger,freeze,position,seconds,density,semitones,shape,spread,feedback,reverse,oscillator,beads)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
