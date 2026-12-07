EurorackPeaksFunction : UGen {
    *ar { |gate, one, two, three, four, mode, seed, auxGate|
        ^this.multiNew('audio', gate, one, two, three, four, mode, seed, auxGate)
    }
}
