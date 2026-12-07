EurorackStageOscillator : MultiOutUGen {
    *ar { |gate, ratio, shape, function| ^this.multiNew('audio', gate, ratio, shape, function) }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
