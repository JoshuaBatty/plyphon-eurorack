EurorackWarpsVocoder : UGen {
    *ar { |modulator, carrier, release, formant|
        ^this.multiNew('audio',modulator,carrier,release,formant)
    }
}
