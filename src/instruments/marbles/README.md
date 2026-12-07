# Marbles

The six main buses carry T1, T2, T3, X1, X2 and X3. Existing patches
use the original three sample-and-holds. Select Identical, Bump or Tilt
with `xy_mode` to use the Marbles X/Y generator. Set `out_y` to a
free audio bus to receive Y. The default of -1 leaves Y disconnected.
With X/Y enabled, T uses the selected generator model. The original
patch setting selects complementary Bernoulli so each X lane follows
the phase of its audible T gate.

- `clock_x` selects individual T ramps, one shared T ramp, or an
  external clock. In external mode, connect `input_x_clock` or use the
  clock on `input_clock`. Y divides the clock for X2 by `ratio_y`.
- `spread` changes the X distribution from a constant through a
  continuous distribution to a choice between its endpoints. `bias_x`
  sets its center. Identical applies these settings to all three lanes.
  Bump reverses them on the outside lanes. Tilt uses reversed settings
  on X1, centered settings on X2 and the requested settings on X3.
- `steps_x` moves from glide to sample-and-hold at 0.5. Higher values
  progressively remove low-weight notes from the selected scale. Y has
  its own spread, bias, steps and range.
- `deja_vu_x` selects fresh draws, the existing `memory` parameter, or a
  locked loop of `length` steps. Above half, memory can jump between
  steps. A shared X clock replays one history across the three lanes.
- `register_x` samples `register_note + input_register` at clock edges.
  Supply a pitch offset in semitones from -60 to +60. With a shared clock,
  Identical shifts the samples through X1, X2 and X3. Bump delays X3 by
  one sample. Tilt uses the same sample on all three lanes. Spread and
  bias set the transposition.
- `xy_units` selects normalized floats or pitch offsets in semitones.
  Narrow positive, positive and bipolar span 0 to 0.4, 0 to 1, and -1 to
  1 in normalized units, or 0 to 24, 0 to 60, and -60 to 60 semitones.
  Register transposition and scale rounding can extend those ranges.

The T and X/Y sections use separate streams initialized with the same
seed. This keeps the existing T sequence stable as X/Y settings change.
Y uses the selected scale when its steps control selects quantization.
Clock connection changes take effect directly. Register inputs follow
the source's short reacquisition window at 6,400 updates per second.

## Learn a scale

1. Choose one of the six scale slots, or select User to keep the factory
   slots available. Set `scale_edit` to Learn. The recorder remembers
   the slot selected at the start of the take.
2. Send pitch in semitones through `learn_note` and gate each note with
   `learn_gate`. A host can also supply audio buffers at
   `input_learn_note` and `input_learn_gate`. The note and gate controls
   add to their respective buses. While learning, X and connected Y
   outputs monitor the pitch in the selected units.
3. Set `scale_edit` to Play. A held final note counts once. Two distinct
   pitch classes are enough to make a scale. Up to 16 classes fit.
   Notes within one third of a semitone are grouped, and more frequent
   classes remain in the scale at higher steps settings.

Scales belong to each running synth. A short take with fewer than two
classes preserves the previous scale. Restore factory reloads the
selected slot, or the major scale for User. For a new synth, the host
can replay the learning notes and gates to restore a custom scale.
