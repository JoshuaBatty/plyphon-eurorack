// Compile each instrument into the temporary directory supplied by build_bank.py.
(
var instruments = thisProcess.argv[0], target = thisProcess.argv[1];
try {
    File.readAllString(instruments +/+ "bank.txt").split(Char.nl).do { |line|
        var id = line.stripWhiteSpace, definition, controls;
        if(id.size > 0) {
            definition = (instruments +/+ id +/+ (id ++ ".scd")).load;
            if(definition.isKindOf(SynthDef).not or: { definition.name.asString != ("eurorack." ++ id) }) {
                Error("Expected eurorack." ++ id).throw;
            };
            definition.writeDefFile(target);
            controls = definition.allControlNames.collect { |control| control.name.asString };
            File.use(target +/+ (id ++ ".controls"), "w", { |file| file.write(controls.join(" ")) });
        };
    };
    0.exit;
} { |error|
    error.reportError;
    1.exit;
};
)
