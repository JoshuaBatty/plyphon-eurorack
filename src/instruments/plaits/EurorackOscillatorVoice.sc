EurorackOscillatorVoice : MultiOutUGen {
    *ar { |freq, harmonics, timbre, morph, model, gate=0, mode=0, decay=0.5, colour=0,speechProsody=0,speechSpeed=0,pitchDepth=0,timbreDepth=0,morphDepth=0,resourceBuffer=(-1),resourceRevision=0,level=nil,levelPatched=nil, pitch=nil,timbreCV=nil,morphCV=nil,pitchPatched=nil,timbrePatched=nil,morphPatched=nil|
        ^this.multiNew('audio',freq,harmonics,timbre,morph,model,gate,mode,decay,colour,speechProsody,speechSpeed,pitchDepth,timbreDepth,morphDepth,resourceBuffer,resourceRevision,level ? 0,levelPatched ? level.notNil.asInteger,
            pitch ? 0,timbreCV ? 0,morphCV ? 0,pitchPatched ? pitch.notNil.asInteger,
            timbrePatched ? timbreCV.notNil.asInteger,morphPatched ? morphCV.notNil.asInteger)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
