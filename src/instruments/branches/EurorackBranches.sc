EurorackBranches : MultiOutUGen {
    *ar { |gateA, gateB, biasA, biasB, toggleA, latchA, toggleB, latchB|
        ^this.multiNew('audio', gateA, gateB, biasA, biasB, toggleA, latchA, toggleB, latchB)
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
