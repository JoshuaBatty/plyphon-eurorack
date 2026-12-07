EurorackStreamsGain : UGen {
    *ar { |signal, excite, mode, threshold, amount|
        ^this.multiNew('audio',signal,excite,mode,threshold,amount)
    }
}
