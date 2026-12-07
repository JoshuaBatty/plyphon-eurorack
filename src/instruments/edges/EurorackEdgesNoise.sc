EurorackEdgesNoise : UGen {
    *ar { |frequency, wave, sineCrush=0| ^this.multiNew('audio', frequency, wave, sineCrush) }
}
