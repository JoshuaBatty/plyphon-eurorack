SynthDef("eurorack.warps", { |input_carrier=0, input_modulator=0, algorithm=0, timbre=0.5, internal=0, frequency=110, out=0, crossmod= -1, shift_mode=0, shift=0.5, shift_cv=0, shift_feedback=0, shift_mix=1, vocoder_release= -1, panel_algorithm= -1, carrier_shape=0, carrier_drive=0.5, modulator_drive=0.5|
    var carrier = In.ar(input_carrier, 1);
    var modulator = In.ar(input_modulator, 1);
    var a = Select.ar(internal,[carrier,SinOsc.ar(frequency),Saw.ar(frequency)]);
    var b = modulator;
    var vocoder = Mix.fill(10,{ |i|
        var f = 100 * (1.52 ** i);
        BPF.ar(a,f,0.28) * Amplitude.ar(BPF.ar(b,f,0.28),0.003,0.018+(timbre*0.09))
    }) * 8;
    var modes = [XFade2.ar(a,b,timbre*2-1),((a+b)*(1+(timbre*5))).fold2(1),a*b*(1+(timbre*2)),(a>(b*(0.1+timbre)))*2-1,vocoder];
    var shifting = shift_mode >= 1;
    var processed = EurorackCrossMod.ar(b, a, Select.kr(shifting,[crossmod,-1]), timbre, SelectX.ar(algorithm,modes));
    var shifted = EurorackWarpsShifter.ar(carrier,b,shift_mode,shift,shift_cv,timbre,shift_feedback,shift_mix);
    var release = Select.kr(shifting,[vocoder_release,-1]);
    var bank = EurorackWarpsVocoder.ar(b,a,release,timbre);
    var old = [Select.ar(release>=0,[Select.ar(shifting,[processed,shifted[0]]),bank]),Select.ar(shifting,[a,shifted[1]])];
    var panel = EurorackWarpsPanel.ar(carrier,b,panel_algorithm,timbre,carrier_shape,frequency,carrier_drive,modulator_drive);
    Out.ar(out, [Select.ar(panel_algorithm>=0,[old[0],panel[0]]),Select.ar(panel_algorithm>=0,[old[1],panel[1]])]);
})
