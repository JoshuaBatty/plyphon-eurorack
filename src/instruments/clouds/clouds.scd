SynthDef("eurorack.clouds", { |input_left=0, input_right=0, input_trigger=0, freeze=0, position=0.25, size=0.12, density=15, pitch=0, texture=0.65, spread=0.3, feedback=0, reverb=0, mix=0.7, out=0, playback=0|
    var left = In.ar(input_left, 1);
    var right = In.ar(input_right, 1);
    var trigger = In.ar(input_trigger, 1);
    var wet = EurorackTape.ar(left,right,trigger,freeze,position,size,density,pitch,texture,spread,feedback,0,0,0,playback);
    var spectral = playback >= 2.5;
    var bins = EurorackCloudsSpectral.ar(left,right,trigger,spectral,freeze,position,size,density,pitch,texture,feedback);
    var space = FreeVerb2.ar(Select.ar(spectral,[wet[0],bins[0]]),Select.ar(spectral,[wet[1],bins[1]]),reverb,0.8,0.5);
    Out.ar(out, XFade2.ar([left,right],space,mix*2-1));
})
