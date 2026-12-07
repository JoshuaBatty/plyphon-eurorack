EurorackCrossMod : UGen {
    *ar { |modulator, carrier, crossmod=0, timbre=0.5, other=0|
        ^this.multiNew('audio', modulator, carrier, crossmod, timbre, other)
    }
}
