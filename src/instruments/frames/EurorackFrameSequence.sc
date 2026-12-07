EurorackFrameSequence : MultiOutUGen {
    *ar { |clock, mode, frame, buffer, emit, start, end, gain, response|
        ^this.multiNewList(['audio',clock,mode,frame,buffer,emit] ++ start ++ end ++ gain ++ response)
    }
    init { |...args| inputs = args; ^this.initOutputs(5, rate) }
}
