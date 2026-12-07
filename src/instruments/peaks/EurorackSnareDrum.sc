EurorackSnareDrum : UGen {
    *ar { |gate, frequency=0.5, tone=0, snappy=0.5, decay=0.5, enabled=1, seed=33|
        ^this.multiNew('audio', gate, frequency, tone, snappy, decay, enabled, seed)
    }
}
