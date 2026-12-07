EurorackBassDrum : UGen {
    *ar { |gate, pitch=0.5, punch=1, tone=0.5, decay=0.5, enabled=1|
        ^this.multiNew('audio', gate, pitch, punch, tone, decay, enabled)
    }
}
