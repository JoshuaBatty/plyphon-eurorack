EurorackElementsBody : MultiOutUGen {
    *ar { |raw, bow, mute, bleed, frequency, geometry, brightness, damping, position, space, enabled|
        ^this.multiNew('audio',raw,bow,mute,bleed,frequency,geometry,brightness,damping,position,space,enabled)
    }
    *excited { |external, gate, blowIn, strength, frequency, geometry, brightness, damping, position, space, enabled, bow, blow, strike, model, shape, timbre, signature, envelope, friction, flow, air|
        ^this.multiNew('audio',external,gate,blowIn,strength,frequency,geometry,brightness,damping,position,space,enabled,bow,blow,strike,model,shape,timbre,signature,envelope,friction,flow,air)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
