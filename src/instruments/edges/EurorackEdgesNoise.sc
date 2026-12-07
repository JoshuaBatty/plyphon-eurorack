EurorackEdgesNoise : UGen {
    *ar { |frequency, wave, sineCrush=0, gate=1|
        ^this.multiNew('audio', frequency, wave, sineCrush, gate)
    }
}
