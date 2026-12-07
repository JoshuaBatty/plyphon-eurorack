EurorackYarnsVoice : UGen {
    *ar { |pitchCV, note, gate, mode, playedNote=0, usePlayedNote=0|
        ^this.multiNew('audio',pitchCV,note,gate,mode,playedNote,usePlayedNote)
    }
}
