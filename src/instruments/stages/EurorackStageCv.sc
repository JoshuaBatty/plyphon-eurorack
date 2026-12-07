EurorackStageCv : MultiOutUGen {
    *ar { |gate, cv, response, function| ^this.multiNew('audio', gate, cv, response, function) }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
