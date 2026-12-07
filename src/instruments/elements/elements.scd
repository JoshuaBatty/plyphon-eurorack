SynthDef("eurorack.elements", { |input_gate=0, input_external=0, frequency=110, bow=0.1, blow=0.15, strike=0.7, geometry=0.25, brightness=0.5, damping=0.5, position=0.25, space=0.15, out=0, strike_model=0, strike_shape=0.5, strike_timbre=0.5, strike_signature=0, voice=0, envelope_shape=1, bow_timbre=0.5, blow_shape=0.5, blow_timbre=0.5, strength=0.5, input_blow= -1|
    var gate = In.ar(input_gate, 1);
    var external = In.ar(input_external, 1);
    var edge = Trig1.ar(HPZ1.ar(gate>0).max(0),SampleDur.ir);
    var breath = BPF.ar(PinkNoise.ar, (frequency*(2+(brightness*12))).clip(40,12000),0.5);
    var friction = LPF.ar(PinkNoise.ar, 80+(brightness*1800)) * (1+(SinOsc.ar(frequency)*0.2));
    var energy = LagUD.ar(gate.clip(0,1),0.02,0.045);
    var hit = Decay2.ar(edge,0.0005,0.004+0.024*(1-brightness))*WhiteNoise.ar;
    var contact = EurorackElementsStrike.ar(gate,strike_model,strike_shape,strike_timbre,strike_signature,strike);
    var sustained = external + (energy*((friction*bow)+(breath*blow)));
    var excitation = Select.ar(strike_model>=1,[sustained+(hit*strike),sustained+contact[0]]);
    var resonated = EurorackResonator.ar(excitation,0,frequency,geometry,brightness,damping*0.8,position,contact[1]*0.8);
    var legacy = FreeVerb2.ar(resonated[0]+contact[2],resonated[1]+contact[2],space,0.8,0.3);
    var blowIn = In.ar(input_blow.max(0),1) * (input_blow>=0);
    var model = voice.round.clip(0,4).max(strike_model>=4);
    var original = model>=1;
    var native = EurorackElementsBody.excited(external,gate,blowIn,strength,frequency,geometry,brightness,damping,position,space,model,bow,blow,strike,strike_model,strike_shape,strike_timbre,strike_signature,envelope_shape,bow_timbre,blow_shape,blow_timbre);
    Out.ar(out, 2.collect { |i| Select.ar(original,[legacy[i],native[i]]) });
})
