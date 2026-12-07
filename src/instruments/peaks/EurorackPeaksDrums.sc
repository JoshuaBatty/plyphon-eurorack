EurorackPeaksDrums : UGen {
    *ar { |gate, frequency, amount, decay, color, mode, seed|
        ^this.multiNew('audio', gate, frequency, amount, decay, color, mode, seed)
    }
}
