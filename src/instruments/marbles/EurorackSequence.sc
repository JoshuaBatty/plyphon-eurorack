EurorackSequence : UGen {
    *ar { |clock,memory,length,seed| ^this.multiNew('audio',clock,memory,length,seed) }
}
