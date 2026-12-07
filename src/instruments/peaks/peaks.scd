SynthDef("eurorack.peaks", { |input_trig_a=0, input_trig_b=0, mode_a=0, mode_b=2, attack=0.01, decay=0.2, sustain=0.5, release=0.2, rate=2, tone=55, out=0, bd_pitch=0.5, bd_punch=1, bd_tone=0.5, bd_decay=0.5, sd_frequency=0.5, sd_tone=0, sd_snappy=0.5, sd_decay=0.5, fm_frequency=0.5, fm_amount=0.5, fm_decay=0.5, fm_color=0.5, a1=0.5, a2=0.5, a3=0.5, a4=0.5, b1=0.5, b2=0.5, b3=0.5, b4=0.5|
    var trig_a = In.ar(input_trig_a, 1);
    var trig_b = In.ar(input_trig_b, 1);
    var channel = { |gate,mode,seed,auxGate,p|
        var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
        var env = EnvGen.ar(Env.adsr(attack,decay,sustain,release), gate);
        var phase = Phasor.ar(edge,rate*SampleDur.ir,0,1);
        var body = Decay2.ar(edge,0.001,decay);
        var pitch = Decay.ar(edge,0.035);
        var kick = SinOsc.ar(tone*(1+(pitch*3))) * body;
        var snare = (BPF.ar(WhiteNoise.ar,2200,0.7) + (SinOsc.ar(tone*3)*0.3)) * body;
        var bass = EurorackBassDrum.ar(gate,bd_pitch,bd_punch,bd_tone,bd_decay,(mode >= 4)*(mode < 5));
        var resonantSnare = EurorackSnareDrum.ar(gate,sd_frequency,sd_tone,sd_snappy,sd_decay,(mode >= 5)*(mode < 6),seed);
        var metallic = EurorackPeaksDrums.ar(gate,fm_frequency,fm_amount,fm_decay,fm_color,mode,seed);
        var function = EurorackPeaksFunction.ar(gate,p[0],p[1],p[2],p[3],mode,seed,auxGate);
        Select.ar(mode.min(8),[env,(phase*2pi).sin,kick,snare,bass,resonantSnare,metallic,metallic,function])
    };
    Out.ar(out, [channel.value(trig_a,mode_a,33,trig_b,[a1,a2,a3,a4]),channel.value(trig_b,mode_b,34,0,[b1,b2,b3,b4])]);
})
