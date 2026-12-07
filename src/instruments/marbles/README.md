# Marbles

The six main buses carry T1, T2, T3, X1, X2 and X3. Existing patches
use the original three sample-and-holds. Select Identical, Bump or Tilt
with `xy_mode` to use the Marbles X/Y generator. Set `out_y` to a
free audio bus to receive Y. The default of -1 leaves Y disconnected.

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
