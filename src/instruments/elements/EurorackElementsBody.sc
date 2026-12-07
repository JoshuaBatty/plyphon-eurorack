EurorackElementsBody : MultiOutUGen {
    *ar { |raw, bow, mute, bleed, frequency, geometry, brightness, damping, position, space, enabled|
        ^this.multiNew('audio',raw,bow,mute,bleed,frequency,geometry,brightness,damping,position,space,enabled)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
