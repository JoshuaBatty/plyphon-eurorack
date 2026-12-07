SynthDef("eurorack.beads", { |input_left=0, input_right=0, input_seed=0, freeze=0, time=0.15, size=0.15, density=8, pitch=0, shape=0.6, scatter=0.2, reverse=0, source=0, feedback=0, reverb=0.2, mix=0.75, out=0, wave_bank=0, wave_quality=3, wave_drift=0, seed_mode=0, seed_sync=0, seed_mono=0, record_quality=0, record_mono=0, delay_clock=0, delay_bandwidth=0.5|
    var left = In.ar(input_left, 1);
    var right = In.ar(input_right, 1);
    var seed = In.ar(input_seed, 1);
    var factory = source >= 2.5;
    var wet = EurorackTape.ar(left,right,seed,freeze,time,size,density,pitch,shape,scatter,feedback,reverse,source,1,0,wave_bank,wave_quality,factory*(seed_mode>=0.5));
    var space = FreeVerb2.ar(wet[0],wet[1],reverb,0.9,0.35);
    var legacy = XFade2.ar([left,right],space,mix*2-1);
    var synth = EurorackBeadsSynth.ar(wet[0],wet[1],factory,wave_bank,wave_quality,pitch,time,wave_drift,freeze,mix,reverb,seed,seed_mode,density,size,shape,scatter,seed_sync,seed_mono);
    var recording = (source<0.5)*(record_quality>=0.5);
    var media = EurorackBeadsRecorder.ar(left,right,seed,record_quality*recording,record_mono,freeze,time,size,density,pitch,shape,scatter,reverse,feedback,reverb,mix,seed_mode,seed_sync,seed_mono,delay_clock,delay_bandwidth);
    var previous = [Select.ar(factory,[legacy[0],synth[0]]),Select.ar(factory,[legacy[1],synth[1]])];
    Out.ar(out,[Select.ar(recording,[previous[0],media[0]]),Select.ar(recording,[previous[1],media[1]])]);
})
