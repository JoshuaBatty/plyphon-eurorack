EurorackResonatorVoice : MultiOutUGen {
    *ar { |excitation, strum, frequency, structure, brightness, damping, position, model, sympathetic_exciter=1, polyphony=1, note=0, note_connected=0, string_synth_fx=4|
        ^this.multiNew('audio', excitation, strum, frequency, structure, brightness, damping, position, model, sympathetic_exciter, polyphony, note, note_connected, string_synth_fx)
    }
    init { |...args| inputs = args; ^this.initOutputs(2, rate) }
}
