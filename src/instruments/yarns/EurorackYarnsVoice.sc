EurorackYarnsVoice : UGen {
    *ar { |pitchCV, note, gate, mode| ^this.multiNew('audio', pitchCV, note, gate, mode) }
}
