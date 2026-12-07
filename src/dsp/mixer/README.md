# Mixer patches

For these three mixers, a bus sample of 1 represents +5 V. Both the signal
and CV inputs can carry DC or change every sample. The bank reads the
selected input buses by default. A silent bus represents a cable carrying
0 V. To leave a jack open, select its panel reference with the channel's
source control. Hosts can set this control from their own cable state.

Each intermediate output has a `break_*` control. Choose **Feed next** to
add that output to the next channel, or **Patched** to end the group there.
Every tap stays available on its own output bus. On Blinds and Veils, set
`cascade` to **Cascade** to enable the chain. Its **Separate** default gives
four independent outputs. For two stereo pairs, select **Cascade**, patch
output B, and read the first pair at B and the second pair at D.

## Shades, original v3.0

Each `source_*` selects the input bus or the channel's open-jack reference.
The jumper supplies +5 V or +10 V. Removing it gives 0 V. The `mode_*`
switch changes the knob range. In **Attenuverter**, the left, centre and
right positions of `gain_*` (−1, 0 and 1) give gains of −1, 0 and 1.
In **Attenuator**, those positions give 0, 0.5 and 1. The existing
`offset_*` controls add a software offset before the gain stage.

For a −2.5 V offset on a sequencer, select **+5 V normal** on A, set
`gain_a` to −0.5 in **Attenuverter**, and feed A into B. Patch the
sequencer to B and set its gain to 1. Output B carries the transposed CV.
[Manual](https://pichenettes.github.io/mutable-instruments-documentation/modules/shades_original/manual/)
and [v3.0 schematic](https://pichenettes.github.io/mutable-instruments-documentation/modules/shades_original/downloads/shades_v30.pdf).

## Blinds v6.0

Each `source_*` selects the signal bus or the +5 V reference. The panel
gain and modulation depth both run from −1 to +1. The channel multiplies
its signal by `gain + depth × CV`, limited to a gain of ±2. For ring
modulation, feed audio to both inputs, centre the gain and turn up the
depth. With the reference selected, the same controls offset and scale
the modulation signal.
[Manual](https://pichenettes.github.io/mutable-instruments-documentation/modules/blinds/manual/),
[gain specifications](https://pichenettes.github.io/mutable-instruments-documentation/modules/blinds/)
and [v6.0 schematic](https://pichenettes.github.io/mutable-instruments-documentation/modules/blinds/downloads/blinds_v60.pdf).

## Veils 2020 v11.0

Each `cv_source_*` selects the gain CV bus or its +8 V reference (1.6
in bus units). `cv_amount_*` is the slider position, from 0 to 1.
`level_*` adds a positive offset after the slider, from 0 to 1.6
(0 to +8 V). An open signal jack uses a silent bus.

The designer's patch graph gives the following gain law. Here `cv` and
`level` use bus units. The bank keeps its existing curve direction.
At 0 the response is linear. At 1 the exponent is 10.

```text
drive = max(0, cv × cv_amount + level)
gain  = drive ^ (1 / (1 − 0.9 × curve))
```

With no offset and full slider travel, +5 V CV gives unity gain at every
curve setting. The +8 V reference gives about 110× gain at maximum curve,
so a small input can reach the output limit. The graph bounds external CV
at the ±12 V supply and clips both the VCA output and each mix at ±11.4 V.
[Manual](https://pichenettes.github.io/mutable-instruments-documentation/modules/veils_2020/manual/),
[designer's response graph](https://www.desmos.com/calculator/hfy87xjw7u)
and [v11.0 schematic](https://pichenettes.github.io/mutable-instruments-documentation/modules/veils_2020/downloads/veils_v110.pdf).

Shades and Blinds use the nominal ±12 V supply as an ideal limit at each
mix output. The transfer into overload, op-amp bandwidth, loading, bleed
and component tolerances have not been measured against physical modules.
