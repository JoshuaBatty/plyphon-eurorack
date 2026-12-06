EurorackSequence : UGen {
    *ar { |clock,memory,length,seed| ^this.multiNew('audio',clock,memory,length,seed) }
}
EurorackSegments : MultiOutUGen {
    *ar { |gate, count, first, last, segments|
        ^this.multiNewList(['audio',gate,count,first,last] ++ segments)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
