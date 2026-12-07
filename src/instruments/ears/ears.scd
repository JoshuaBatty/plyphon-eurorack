SynthDef("eurorack.ears", {
    |input_signal=0, gain_db=12, attack=0.005, release=0.1, threshold=0.1, out=0,
    input_contact=(-1), source=0, attack_setting=0, release_setting=0, threshold_setting=0, gate_level=1|
    var contact = In.ar(input_contact.max(0)) * (input_contact >= 0);
    var signal = Select.ar((source + (input_signal < 0)).min(1), [In.ar(input_signal.max(0)), contact]);
    var amp = (signal * gain_db.dbamp).clip2(2.2);
    var rise = Select.kr(attack_setting, [attack, 0.001, 0.01, 0.1]);
    var fall = Select.kr(release_setting, [release, 0.01, 0.1, 1]);
    var trip = Select.kr(threshold_setting, [threshold, 0.2, 0.4, 0.8]);
    var envelope = Amplitude.ar(amp, rise, fall);
    Out.ar(out, [amp, envelope, (envelope > trip) * gate_level]);
})
