EurorackStreamsProcessor : MultiOutUGen {
    *ar { |excite, mode, shape, amount, channel, signal, linkedDecay=(-1)|
        ^this.multiNew('audio', excite, mode, shape, amount, channel, signal, linkedDecay)
    }
    init { |...args| inputs = args; ^this.initOutputs(3, rate) }
}
