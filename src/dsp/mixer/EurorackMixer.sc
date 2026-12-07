// Build the switched output chain from ordinary units in the SynthDef.
EurorackMixer {
    *outputs { |lanes, breaks, cascade, limit|
        var tap;
        ^lanes.collect { |lane, i|
            if (i == 0) {
                tap = lane;
            } {
                tap = Select.ar(cascade * (1 - breaks[i-1]), [lane, tap + lane]);
            };
            tap = tap.clip(limit.neg, limit);
        }
    }
}
