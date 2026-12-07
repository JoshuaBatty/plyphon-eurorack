SynthDef("eurorack.clouds", { |input_left=0, input_right=0, input_trigger=0, freeze=0, position=0.25, size=0.12, density=15, pitch=0, texture=0.65, spread=0.3, feedback=0, reverb=0, mix=0.7, out=0, playback=0, original_reverb=0, tape_quality=0|
    var left = In.ar(input_left, 1);
    var right = In.ar(input_right, 1);
    var trigger = In.ar(input_trigger, 1);
    var wet = EurorackTape.ar(left,right,trigger,freeze,position,size,density,pitch,texture,spread,feedback,0,0,0,playback);
    var tape = EurorackCloudsTape.ar(left,right,trigger,tape_quality,freeze,position,size,density,pitch,texture,spread,playback,feedback);
    var playbackTape = [Select.ar(tape_quality>0,[wet[0],tape[0]]),Select.ar(tape_quality>0,[wet[1],tape[1]])];
    var spectral = playback >= 2.5;
    var bins = EurorackCloudsSpectral.ar(left,right,trigger,spectral,freeze,position,size,density,pitch,texture,feedback);
    var signal = [Select.ar(spectral,[playbackTape[0],bins[0]]),Select.ar(spectral,[playbackTape[1],bins[1]])];
    var legacy = FreeVerb2.ar(signal[0],signal[1],reverb,0.8,0.5);
    var room = EurorackCloudsRoom.ar(signal[0],signal[1],original_reverb,freeze,reverb,feedback);
    var space = [Select.ar(original_reverb,[legacy[0],room[0]]),Select.ar(original_reverb,[legacy[1],room[1]])];
    Out.ar(out, XFade2.ar([left,right],space,mix*2-1));
})
