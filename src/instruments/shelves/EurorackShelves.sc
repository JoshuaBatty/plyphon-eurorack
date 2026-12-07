EurorackShelves : MultiOutUGen {
    *ar { |signal, low, mid1, mid2, high, lg, mg1, mg2, hg, q1, q2|
        ^this.multiNew('audio', signal, low, mid1, mid2, high, lg, mg1, mg2, hg, q1, q2)
    }
    init { |...args| inputs = args; ^this.initOutputs(7, rate) }
}
