EurorackSegments : MultiOutUGen {
    *ar { |gate, count, first, last, segments, mode=0|
        ^this.multiNewList(['audio',gate,count,first,last] ++ segments ++ [mode])
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
