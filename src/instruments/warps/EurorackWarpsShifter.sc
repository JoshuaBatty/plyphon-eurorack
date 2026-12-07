EurorackWarpsShifter : MultiOutUGen {
    *ar { |carrier, modulator, model, shift, cv, timbre, feedback, mix|
        ^this.multiNew('audio',carrier,modulator,model,shift,cv,timbre,feedback,mix)
    }
    init { |...args| inputs = args; ^this.initOutputs(2,rate) }
}
