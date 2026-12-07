SynthDef("eurorack.frames", { |input_a=0, input_b=0, input_c=0, input_d=0, frame=0, offset=0, start_a=1, end_a=0, start_b=0, end_b=0, start_c=0, end_c=0, start_d=0, end_d=1, out=0, curve_a=1, curve_b=1, curve_c=1, curve_d=1, mode=0, lfo_shape=0, lfo_shape_spread=0.5, lfo_spread=0.5, lfo_coupling=0.5, frame_buffer=(-1),
    input_advance=(-1), out_frame_change=(-1), response_a=(-1), response_b=(-1), response_c=(-1), response_d=(-1)|
    var a = In.ar(input_a, 1);
    var b = In.ar(input_b, 1);
    var c = In.ar(input_c, 1);
    var d = In.ar(input_d, 1);
    var start = [start_a,start_b,start_c,start_d], end = [end_a,end_b,end_c,end_d];
    var linear = start + ((end-start)*frame);
    var gain = EurorackFrameCurves.kr(frame,start,end,[curve_a,curve_b,curve_c,curve_d],linear,frame_buffer);
    var sources = [a,b,c,d]+offset;
    var classic = sources * gain;
    var lfoMode = (mode >= 1) * (mode < 2);
    var lfo = EurorackFramesLfo.ar(frame,lfo_shape,lfo_shape_spread,lfo_spread,lfo_coupling,lfoMode);
    var raw = Array.fill(4, { |i| Select.ar(lfoMode,[K2A.ar(gain[i]),lfo[i]]) });
    var response = [response_a,response_b,response_c,response_d];
    var clock = In.ar(input_advance.max(0)) * (input_advance >= 0);
    var sequence = EurorackFrameSequence.ar(clock,mode,frame,frame_buffer,out_frame_change >= 0,start,end,raw,response);
    var lanes = Array.fill(4, { |i|
        var previous = Select.ar(lfoMode,[classic[i],sources[i]*lfo[i]]);
        Select.ar((mode >= 2).max(response[i] >= 0),[previous,sources[i]*sequence[i]])
    });
    Out.ar(out, lanes ++ [lanes.sum]);
    Out.ar(Select.kr(out_frame_change >= 0,[NumAudioBuses.ir,out_frame_change]),sequence[4]);
})
