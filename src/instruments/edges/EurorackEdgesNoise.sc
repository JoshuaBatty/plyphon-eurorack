EurorackEdgesNoise : UGen {
    *ar { |frequency, wave| ^this.multiNew('audio', frequency, wave) }
}
