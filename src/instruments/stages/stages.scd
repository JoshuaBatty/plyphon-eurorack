SynthDef("eurorack.stages", { |input_trigger=0, count=4, loop_start=0, loop_end=0, type1=0, level1=1, time1=0.01, type2=0, level2=0.5, time2=0.2, type3=1, level3=0.5, time3=0.2, type4=0, level4=0.5, time4=0.2, type5=0, level5=0.5, time5=0.2, type6=0, level6=0.5, time6=0.2, out=0, mode=0, function=0, input_cv=(-1), response=0.5|
    var trigger = In.ar(input_trigger, 1);
    var classic = EurorackSegments.ar(trigger,count,loop_start,loop_end,[type1,level1,time1,type2,level2,time2,type3,level3,time3,type4,level4,time4,type5,level5,time5,type6,level6,time6],mode);
    var cv = Select.ar(input_cv >= 0, [K2A.ar(level1), In.ar(input_cv.max(0))]);
    var single = EurorackStageCv.ar(trigger,cv,response,function);
    var oscillator = EurorackStageOscillator.ar(trigger,response,level1,function);
    Out.ar(out, Array.fill(2, { |i| Select.ar((function>0)+(function>=4), [classic[i], single[i], oscillator[i]]) }));
})
