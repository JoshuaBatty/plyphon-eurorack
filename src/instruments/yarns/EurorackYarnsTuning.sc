EurorackYarnsTuning : MultiOutUGen {
    *ar { |notes, gates, enabled|
        ^this.multiNewList(['audio'] ++ notes ++ gates ++ [enabled])
    }
    init { |...args| inputs = args; ^this.initOutputs(4, rate) }
}
