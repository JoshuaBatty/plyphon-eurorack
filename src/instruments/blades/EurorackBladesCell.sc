EurorackBladesCell : UGen {
    *ar { |signal, freq, res, mode, gain, shape|
        ^this.multiNew('audio', signal, freq, res, mode, gain, shape)
    }
}
