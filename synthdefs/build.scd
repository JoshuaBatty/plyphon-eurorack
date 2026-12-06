// Rebuild the collection with sclang and the adjacent classes directory on its include path.
(
var output = PathName(thisProcess.nowExecutingPath).pathOnly +/+ "eurorack.scsyndef";
var definitions = List.new;
var encoded, bytes, offset;

// Modal Resonator (rings).
definitions.add(SynthDef("eurorack.rings", { |input_excitation=0, input_strum=0, frequency=220, structure=0.25, brightness=0.5, damping=0.3, position=0.25, out=0|
    var excitation = In.ar(input_excitation, 1);
    var strum = In.ar(input_strum, 1);
    Out.ar(out, EurorackResonator.ar(excitation, strum, frequency, structure, brightness, damping, position));
}));

// Triple Attenuverter (shades).
definitions.add(SynthDef("eurorack.shades", { |input_a=0, input_b=0, input_c=0, gain_a=1, gain_b=0, gain_c=0, offset_a=0, offset_b=0, offset_c=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var x = (a + offset_a) * gain_a, y = (b + offset_b) * gain_b, z = (c + offset_c) * gain_c;
    Out.ar(out, [x, x + y, x + y + z]);
}));

// Signal Links (links).
definitions.add(SynthDef("eurorack.links", { |input_a=0, input_b=0, input_c=0, input_d=0, input_e=0, input_f=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var e = In.ar(input_e, 1);
    var f = In.ar(input_f, 1);
    Out.ar(out, [a, a, a, b + c, b + c, (d + e + f) / 3]);
}));

// Rectify Logic Hold (kinks).
definitions.add(SynthDef("eurorack.kinks", { |input_signal=0, input_logic_a=0, input_logic_b=0, input_sample=0, input_clock=0, noise_source=1, out=0|
    var signal = In.ar(input_signal, 1);
    var logic_a = In.ar(input_logic_a, 1);
    var logic_b = In.ar(input_logic_b, 1);
    var sample = In.ar(input_sample, 1);
    var clock = In.ar(input_clock, 1);
    var noise = WhiteNoise.ar;
    Out.ar(out, [signal.neg, signal.max(0), signal.abs, logic_a.min(logic_b), logic_a.max(logic_b), noise, Latch.ar(Select.ar(noise_source, [sample, noise]),clock)]);
}));

// Quad Polarizer (blinds).
definitions.add(SynthDef("eurorack.blinds", { |input_a=0, input_b=0, input_c=0, input_d=0, input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0, gain_a=0, gain_b=0, gain_c=0, gain_d=0, depth_a=1, depth_b=1, depth_c=1, depth_d=1, cascade=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var cv_a = In.ar(input_cv_a, 1);
    var cv_b = In.ar(input_cv_b, 1);
    var cv_c = In.ar(input_cv_c, 1);
    var cv_d = In.ar(input_cv_d, 1);
    var lanes = [a,b,c,d] * ([gain_a,gain_b,gain_c,gain_d] + ([cv_a,cv_b,cv_c,cv_d] * [depth_a,depth_b,depth_c,depth_d]));
    Out.ar(out, lanes.collect { |lane,i| Select.ar(cascade, [lane, lanes.copyRange(0,i).sum]) });
}));

// Quad Dynamics Mixer (veils).
definitions.add(SynthDef("eurorack.veils", { |input_a=0, input_b=0, input_c=0, input_d=0, input_cv_a=0, input_cv_b=0, input_cv_c=0, input_cv_d=0, level_a=0, level_b=0, level_c=0, level_d=0, curve_a=0, curve_b=0, curve_c=0, curve_d=0, cascade=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var cv_a = In.ar(input_cv_a, 1);
    var cv_b = In.ar(input_cv_b, 1);
    var cv_c = In.ar(input_cv_c, 1);
    var cv_d = In.ar(input_cv_d, 1);
    var cv = ([cv_a,cv_b,cv_c,cv_d] + [level_a,level_b,level_c,level_d]).clip(0,1);
    var exponential = ((cv * 4).exp - 1) / (4.exp - 1);
    var lanes = [a,b,c,d] * (cv + ([curve_a,curve_b,curve_c,curve_d] * (exponential-cv)));
    Out.ar(out, lanes.collect { |lane,i| Select.ar(cascade, [lane, lanes.copyRange(0,i).sum]) });
}));

// Contact Envelope (ears).
definitions.add(SynthDef("eurorack.ears", { |input_signal=0, gain_db=12, attack=0.005, release=0.1, threshold=0.1, out=0|
    var signal = In.ar(input_signal, 1);
    var amp = signal * gain_db.dbamp;
    var envelope = Amplitude.ar(amp, attack, release);
    Out.ar(out, [amp, envelope, envelope > threshold]);
}));

// Liquid Filter (ripples).
definitions.add(SynthDef("eurorack.ripples", { |input_signal=0, input_cv=0, frequency=800, resonance=0.25, level=1, out=0|
    var signal = In.ar(input_signal, 1);
    var cv = In.ar(input_cv, 1);
    var f = (frequency * (2 ** cv.clip(-10,10))).clip(10, SampleRate.ir * 0.45);
    var rq = (1 - (resonance * 0.98)).max(0.02);
    var lp = RLPF.ar(signal,f,rq), lp4 = RLPF.ar(lp,f,rq);
    Out.ar(out, [BPF.ar(signal,f,rq), lp, lp4, lp4 * level]);
}));

// Four Band Equalizer (shelves).
definitions.add(SynthDef("eurorack.shelves", { |input_signal=0, low=90, low_gain=0, mid1=400, gain1=0, q1=1, mid2=2300, gain2=0, q2=1, high=8000, high_gain=0, out=0|
    var signal = In.ar(input_signal, 1);
    var cap = SampleRate.ir * 0.45;
    var lowShelf = BLowShelf.ar(signal, low.min(cap), 1, low_gain);
    var peak1 = BPeakEQ.ar(lowShelf, mid1.min(cap), q1.reciprocal, gain1);
    var peak2 = BPeakEQ.ar(peak1, mid2.min(cap), q2.reciprocal, gain2);
    Out.ar(out, BHiShelf.ar(peak2, high.min(cap), 1, high_gain));
}));

// Twin Morph Filter (blades).
definitions.add(SynthDef("eurorack.blades", { |input_a=0, input_b=0, freq_a=600, freq_b=1200, mode_a=0, mode_b=0, drive_a=0, drive_b=0, resonance=0.2, routing=0, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var filter = { |src, hz, drive, mode|
        var driven = src * (1 + (drive*7));
        var folded = XFade2.ar(driven.tanh, driven.fold2(1), drive*2-1);
        var f = hz.min(SampleRate.ir*0.45), rq = 1-(resonance*0.96);
        SelectX.ar(mode*2, [RLPF.ar(folded,f,rq), BPF.ar(folded,f,rq), RHPF.ar(folded,f,rq)])
    };
    var first = filter.value(a,freq_a,drive_a,mode_a);
    var second = filter.value((b*(1-routing)) + (first*routing),freq_b,drive_b,mode_b);
    Out.ar(out, [first, second]);
}));

// Twin Coin Gate (branches).
definitions.add(SynthDef("eurorack.branches", { |input_gate_a=0, input_gate_b=0, bias_a=0.5, bias_b=0.5, toggle=0, latch=0, out=0|
    var gate_a = In.ar(input_gate_a, 1);
    var gate_b = In.ar(input_gate_b, 1);
    var route = { |gate,bias|
        var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
        var decision = TRand.ar(0,1,edge) < bias;
        var choice = Select.ar(toggle, [decision,ToggleFF.ar(edge*decision)]);
        var active = Select.ar(latch, [gate>0,SetResetFF.ar(edge,0)]);
        [active*(1-choice),active*choice]
    };
    Out.ar(out, route.value(gate_a,bias_a) ++ route.value(gate_b,bias_b));
}));

// Four Lane Keyframer (frames).
definitions.add(SynthDef("eurorack.frames", { |input_a=0, input_b=0, input_c=0, input_d=0, frame=0, offset=0, start_a=1, end_a=0, start_b=0, end_b=0, start_c=0, end_c=0, start_d=0, end_d=1, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var start = [start_a,start_b,start_c,start_d], end = [end_a,end_b,end_c,end_d];
    var lanes = ([a,b,c,d]+offset) * (start + ((end-start)*frame));
    Out.ar(out, lanes ++ [lanes.sum]);
}));

// Drum Topography (grids).
definitions.add(SynthDef("eurorack.grids", { |input_clock=0, input_reset=0, x=0.5, y=0.5, kick=0.5, snare=0.5, hat=0.5, chaos=0, mode=0, length1=16, length2=16, length3=16, out=0|
    var clock = In.ar(input_clock, 1);
    var reset = In.ar(input_reset, 1);
    Out.ar(out, EurorackDrumMap.ar(clock,reset,x,y,kick,snare,hat,chaos,mode,length1,length2,length3));
}));

// Four Bit Oscillators (edges).
definitions.add(SynthDef("eurorack.edges", { |freq_a=110, freq_b=165, freq_c=220, freq_d=330, width_a=0.5, width_b=0.25, width_c=0.125, wave=1, out=0|
    var tri = LFTri.ar(freq_d);
    Out.ar(out, [Pulse.ar(freq_a,width_a),Pulse.ar(freq_b,width_b),Pulse.ar(freq_c,width_c),Select.ar(wave,[tri,(tri*7.5).round/7.5,LFNoise0.ar(freq_d),SinOsc.ar(freq_d)])] * 0.2);
}));

// Dual Trigger Processor (peaks).
definitions.add(SynthDef("eurorack.peaks", { |input_trig_a=0, input_trig_b=0, mode_a=0, mode_b=2, attack=0.01, decay=0.2, sustain=0.5, release=0.2, rate=2, tone=55, out=0|
    var trig_a = In.ar(input_trig_a, 1);
    var trig_b = In.ar(input_trig_b, 1);
    var channel = { |gate,mode|
        var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
        var env = EnvGen.ar(Env.adsr(attack,decay,sustain,release), gate);
        var phase = Phasor.ar(edge,rate*SampleDur.ir,0,1);
        var body = Decay2.ar(edge,0.001,decay);
        var pitch = Decay.ar(edge,0.035);
        var kick = SinOsc.ar(tone*(1+(pitch*3))) * body;
        var snare = (BPF.ar(WhiteNoise.ar,2200,0.7) + (SinOsc.ar(tone*3)*0.3)) * body;
        Select.ar(mode,[env,(phase*2pi).sin,kick,snare])
    };
    Out.ar(out, [channel.value(trig_a,mode_a),channel.value(trig_b,mode_b)]);
}));

// Tidal Function (tides).
definitions.add(SynthDef("eurorack.tides", { |input_trigger=0, frequency=2, slope=0.5, shape=0.5, smoothness=0.5, mode=0, out=0|
    var trigger = In.ar(input_trigger, 1);
    var edge = Trig1.ar(HPZ1.ar(trigger>0).max(0),SampleDur.ir);
    var phase = Select.ar(mode,[Phasor.ar(edge,frequency*SampleDur.ir,0,1),Sweep.ar(edge,frequency).clip(0,1)]);
    var tri = (phase/slope).min((1-phase)/(1-slope)).clip(0,1);
    var curve = tri.pow(2 ** ((0.5-shape)*4));
    var folded = (curve*(1+((smoothness-0.5).max(0)*8))).fold(0,1);
    var value = LPF.ar(folded,(frequency*(2 ** (smoothness*20+1))).clip(10,SampleRate.ir*0.45));
    Out.ar(out, [value, (value*2)-1, (phase>=slope)*(phase<1), phase<slope]);
}));

// Four Phase Functions (tides2).
definitions.add(SynthDef("eurorack.tides2", { |input_reset=0, frequency=1, slope=0.5, shape=0.5, shift=0.5, mode=0, out=0|
    var reset = In.ar(input_reset, 1);
    var edge = Trig1.ar(HPZ1.ar(reset>0).max(0),SampleDur.ir);
    var lanes = Array.fill(4, { |i|
        var ratio = Select.kr(mode,[1,1+(i*shift),1]);
        var phase = (Phasor.ar(edge,frequency*ratio*SampleDur.ir,0,1) + Select.kr(mode,[shift*i/4,0,0])).wrap(0,1);
        var tri = (phase/slope).min((1-phase)/(1-slope)).clip(0,1);
        tri.pow(2 ** ((0.5-shape)*4)) * Select.kr(mode,[1,1,1-(shift*i/3)])
    });
    Out.ar(out, lanes);
}));

// Note to Pitch and Gate (yarns).
definitions.add(SynthDef("eurorack.yarns", { |input_gate_a=0, input_gate_b=0, input_gate_c=0, input_gate_d=0, note_a=60, note_b=64, note_c=67, note_d=72, reference=60, bend=0, glide=0, out=0|
    var gate_a = In.ar(input_gate_a, 1);
    var gate_b = In.ar(input_gate_b, 1);
    var gate_c = In.ar(input_gate_c, 1);
    var gate_d = In.ar(input_gate_d, 1);
    var pitches = [note_a,note_b,note_c,note_d].collect { |note| K2A.ar(Lag.kr((note+bend-reference)/12,glide)) };
    Out.ar(out, [pitches,[gate_a>0,gate_b>0,gate_c>0,gate_d>0]].flop.flat);
}));

// Twin Dynamics Gate (streams).
definitions.add(SynthDef("eurorack.streams", { |input_a=0, input_b=0, input_excite_a=0, input_excite_b=0, mode=0, level=0.5, attack=0.005, release=0.1, threshold=0.25, ratio=4, out=0|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var excite_a = In.ar(input_excite_a, 1);
    var excite_b = In.ar(input_excite_b, 1);
    var channel = { |sig,side|
        var envelope = Amplitude.ar(side,attack,release).max(0.0001);
        var gain = (envelope/threshold).max(1).pow(ratio.reciprocal-1);
        sig * Select.ar(mode,[(side+level).clip(0,1),envelope,gain])
    };
    Out.ar(out, [channel.value(a,excite_a),channel.value(b,excite_b)]);
}));

// Cross Modulator (warps).
definitions.add(SynthDef("eurorack.warps", { |input_carrier=0, input_modulator=0, algorithm=0, timbre=0.5, internal=0, frequency=110, out=0|
    var carrier = In.ar(input_carrier, 1);
    var modulator = In.ar(input_modulator, 1);
    var a = Select.ar(internal,[carrier,SinOsc.ar(frequency),Saw.ar(frequency)]);
    var b = modulator;
    var vocoder = Mix.fill(10,{ |i|
        var f = 100 * (1.52 ** i);
        BPF.ar(a,f,0.28) * Amplitude.ar(BPF.ar(b,f,0.28),0.003,0.018+(timbre*0.09))
    }) * 8;
    var modes = [XFade2.ar(a,b,timbre*2-1),((a+b)*(1+(timbre*5))).fold2(1),a*b*(1+(timbre*2)),(a>(b*(0.1+timbre)))*2-1,vocoder];
    Out.ar(out, [SelectX.ar(algorithm,modes),a]);
}));

// Macro Wavetable (braids).
definitions.add(SynthDef("eurorack.braids", { |input_sync=0, frequency=110, timbre=0.25, color=0.25, model=0, out=0|
    var sync = In.ar(input_sync, 1);
    Out.ar(out, EurorackWavetable.ar(frequency,timbre,color,model,sync) * 0.35);
}));

// FM Macro Voice (plaits).
definitions.add(SynthDef("eurorack.plaits", { |frequency=220, harmonics=0.4, timbre=0.35, morph=0.5, out=0|
    Out.ar(out, EurorackFmVoice.ar(frequency,harmonics,timbre,morph) * 0.35);
}));

// Frozen Grain Cloud (clouds).
definitions.add(SynthDef("eurorack.clouds", { |input_left=0, input_right=0, input_trigger=0, freeze=0, position=0.25, size=0.12, density=15, pitch=0, texture=0.65, spread=0.3, feedback=0, reverb=0, mix=0.7, out=0|
    var left = In.ar(input_left, 1);
    var right = In.ar(input_right, 1);
    var trigger = In.ar(input_trigger, 1);
    var wet = EurorackTape.ar(left,right,trigger,freeze,position,size,density,pitch,texture,spread,feedback,0,0,0);
    var space = FreeVerb2.ar(wet[0],wet[1],reverb,0.8,0.5);
    Out.ar(out, XFade2.ar([left,right],space,mix*2-1));
}));

// Seeded Grain Texture (beads).
definitions.add(SynthDef("eurorack.beads", { |input_left=0, input_right=0, input_seed=0, freeze=0, time=0.15, size=0.15, density=8, pitch=0, shape=0.6, scatter=0.2, reverse=0, source=0, feedback=0, reverb=0.2, mix=0.75, out=0|
    var left = In.ar(input_left, 1);
    var right = In.ar(input_right, 1);
    var seed = In.ar(input_seed, 1);
    var wet = EurorackTape.ar(left,right,seed,freeze,time,size,density,pitch,shape,scatter,feedback,reverse,source,1);
    var space = FreeVerb2.ar(wet[0],wet[1],reverb,0.9,0.35);
    Out.ar(out, XFade2.ar([left,right],space,mix*2-1));
}));

// Repeating Random Sampler (marbles).
definitions.add(SynthDef("eurorack.marbles", { |input_clock=0, rate=0, bias=0.5, spread=0.8, memory=0.5, length=8, seed=1, out=0|
    var clock = In.ar(input_clock, 1);
    var pulse = (clock+(Trig1.ar(Impulse.ar(rate.max(0.001)),0.004)*(rate>0)))>0;
    var values = Array.fill(4,{ |i| EurorackSequence.ar(pulse,memory,length,seed+(i*1009)) });
    var choice = values[0] < bias;
    Out.ar(out, [pulse*choice,pulse,pulse*(1-choice)] ++ (values.copyRange(1,3).collect { |v| ((v-0.5)*spread + bias).clip(0,1) }));
}));

// Six Segment Generator (stages).
definitions.add(SynthDef("eurorack.stages", { |input_trigger=0, count=4, loop_start=0, loop_end=0, type1=0, level1=1, time1=0.01, type2=0, level2=0.5, time2=0.2, type3=1, level3=0.5, time3=0.2, type4=0, level4=0.5, time4=0.2, type5=0, level5=0.5, time5=0.2, type6=0, level6=0.5, time6=0.2, out=0|
    var trigger = In.ar(input_trigger, 1);
    Out.ar(out, EurorackSegments.ar(trigger,count,loop_start,loop_end,[type1,level1,time1,type2,level2,time2,type3,level3,time3,type4,level4,time4,type5,level5,time5,type6,level6,time6]));
}));

// Excited Modal Voice (elements).
definitions.add(SynthDef("eurorack.elements", { |input_gate=0, input_external=0, frequency=110, bow=0.1, blow=0.15, strike=0.7, geometry=0.25, brightness=0.5, damping=0.5, position=0.25, space=0.15, out=0|
    var gate = In.ar(input_gate, 1);
    var external = In.ar(input_external, 1);
    var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
    var breath = BPF.ar(PinkNoise.ar, (frequency*(2+(brightness*12))).clip(40,12000),0.5);
    var friction = LPF.ar(PinkNoise.ar, 80+(brightness*1800)) * (1+(SinOsc.ar(frequency)*0.2));
    var energy = LagUD.ar(gate.clip(0,1),0.02,0.045);
    var hit = Decay2.ar(edge,0.0005,0.004+0.024*(1-brightness))*WhiteNoise.ar;
    var excitation = external + (energy*((friction*bow)+(breath*blow))) + (hit*strike);
    var resonated = EurorackResonator.ar(excitation,0,frequency,geometry,brightness,damping*0.8,position);
    Out.ar(out, FreeVerb2.ar(resonated[0],resonated[1],space,0.8,0.3));
}));

// Keep the SCgf header once. The remaining bytes are consecutive definition records.
encoded = definitions.collect { |definition| definition.asBytes };
bytes = Int8Array.newClear(10 + encoded.sum { |item| item.size - 10 });
8.do { |i| bytes[i] = encoded[0][i] };
bytes[8] = definitions.size.div(256);
bytes[9] = definitions.size % 256;
offset = 10;
encoded.do { |item|
    (item.size - 10).do { |i| bytes[offset + i] = item[10 + i] };
    offset = offset + item.size - 10;
};
File.use(output, "wb", { |file| file.write(bytes) });
("wrote " ++ definitions.size ++ " definitions to " ++ output).postln;
0.exit;
)
