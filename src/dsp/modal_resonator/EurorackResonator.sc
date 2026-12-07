EurorackResonator : MultiOutUGen {
    *ar { |input, strum, freq=220, structure=0.25, brightness=0.5, damping=0.3, position=0.25, contact|
        var ports = ['audio',input,strum,freq,structure,brightness,damping,position];
        ^this.multiNewList(if(contact.isNil, { ports }, { ports ++ [contact] }))
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
