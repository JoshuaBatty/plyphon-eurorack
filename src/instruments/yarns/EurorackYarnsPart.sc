EurorackYarnsPart : MultiOutUGen {
    *ar { |notes, gates, clock, reset, playback, division, gateLength, octaves, direction, pattern, length, fill, rotate|
        ^this.multiNewList(['audio'] ++ notes ++ gates ++ [clock,reset,playback,division,gateLength,octaves,direction,pattern,length,fill,rotate])
    }
    init { |...args| inputs = args; ^this.initOutputs(8, rate) }
}
