EurorackElementsStrike : MultiOutUGen {
    *ar { |gate, model, shape, timbre, signature, level|
        ^this.multiNew('audio',gate,model,shape,timbre,signature,level)
    }
    init { |...args| inputs = args; ^this.initOutputs(3,rate) }
}
