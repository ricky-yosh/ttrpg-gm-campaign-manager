# Does the marker survive an edge reveal?

[Progress](README.md) · [J2-M.3](../docs/architecture/map-checks.md#gm-gestures) · [Held brush](brush25.md)

**Keep the badges above the brush and before the mode label.**
At fit zoom the GM could see “GM only · Hero” without its marker.
[Finish the parent paints](../pkg/gmmap/paint.blood) before emitting
the child callout. The [ordering test](../pkg/gmmap/fog_view_tests.blood)
checks the pin and token separately from the transparent cursor ring.

## Hand calculation

Use the synthetic 16 × 16 Bridge with a four-unit grid starting at (1, 1).
The [mounted window](../tests/gm/edge.blood) is 1180 × 760 at 1×. The
1142 × 646 canvas starts at (38, 81). For zoom *z*, scale by (646 × *z*) / 16,
center horizontally at x = 609 and align the top at y = 81.

- Drag (3, 3) through x = 4.75 to x = 5. The ghost stays at (3, 3)
  until the tie, which rounds up to (7, 3). Release commits once.
- On the closed 4 × 4 mask, sweep a square radius of one cell along
  (2, 2), (6, 2), (10, 2). Clip at the raster. Open columns [0, 4)
  on rows 0 and 1. Save both runs together as `ff00`.
- At fit and 2× repeat with both moves between redraws. Check visible
  pixels in every cell, the [owner’s complete rows](../tests/native/edge.blood),
  journal and stacks after each release, Undo and Redo. Reopen in release
  with the same rows and empty session history.

## Debian 13 x86-64, Blood 0.0.25

Run the [four offscreen cases](../tests/native/README.md#live-trials)
with matched `849ba037` binaries (release 63790566). In `f0c1307f` the
four commands passed but the fit captures in `run-6V1Wm4yT` had paper at
(7, 3). Compare `dec28/visual/sheets/edge25-hero.jpg` with the first fix
at `02933e9b`. Its initial badge counter also counted the cursor.

At `154f6416`, `scripts/test.sh pkg/maps pkg/gmmap` passed 96 tests.
Ten driver tests and all four walks passed with pixel checks in the probe.
Checked 1,534 input hashes, 34 frames and 24 owner changes. See
`gm-prep25/build/evidence/native/run-IYBHXctK` and
`dec28/studio/edge25-{wrap5,driver5,run5,proof5}.log`.
Keep the [approved route](motion25.md), Mac input and player pixels separate.

## Integrated retest

At [the shared revision](sibling-replay25.md#integrated-retest) all
four private walks passed in `gm-join25/build/evidence/native/run-TeTpICfT`.
Verified 34 frames, the marker pixels and 24 owner changes through both
zoom levels, including delivery of the samples between redraws.
