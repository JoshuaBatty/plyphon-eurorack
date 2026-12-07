EurorackYarnsPart : MultiOutUGen {
    *ar { |notes, gates, clock, reset, playback, division, gateLength, octaves, direction, pattern, length, fill, rotate, buffer=(-1), record=0, rest=0, tie=0, slide=0, velocity=100|
        ^this.multiNewList(['audio'] ++ notes ++ gates ++ [clock,reset,playback,division,gateLength,octaves,direction,pattern,length,fill,rotate,buffer,record,rest,tie,slide,velocity])
    }
    init { |...args| inputs = args; ^this.initOutputs(8, rate) }
}
