# Can a portrait cover another pane?

[Progress](README.md) · [Q61](../docs/architecture/matrix.md#q61) · [J3-V.6](../docs/architecture/live-checks.md#introduce-an-npc)

**Inspection now stays in the selected Records tile.** The
[private inspector](../pkg/desktop/inspection.blood) folds the directory
while sharing the tile. Back to Records remains available. In a very
narrow tile the card covers the form and blocks input to covered controls.
Escape returns to the trigger. Maximize, tabs and dividers stay put.

## Linux checks

Blood 0.0.25, Debian 13 x86-64. Repeat the [mounted cases](../pkg/desktop/chrome_bounds_tests.blood)
at 1180 and 1600 points, beside Map and Activity and in stacked panes.
Check 1.8× and 2× text in the side split. At 2× an obscured Back button
could be clicked at `a76ee867`. The fix at `6b728d9d` blocks that click
and removes the hidden button from the accessibility tree. The 1× short
stack scrolls from Close to Stage and back with Tab and Shift-Tab.
Manual scrolling stays put. Safety controls and the Map stay visible.

- `scripts/test.sh` passed 120 selected Records and desktop checks.
  `scripts/blood test --engine native pkg/gmstyle/*_tests.blood` passed
  11 including focused paging. Keep `dec28/studio/portrait-room25-`
  logs `occlude1`, `occlude2`, `wrapped4`, `style4`, `window4`, `confirm4`.
- Run [gm-offscreen](../tests/native/README.md) cases `portrait-private`,
  `portrait-live` and `held-style`. All passed in
  `gm-window25/build/evidence/native/run-UQm5fahS`. The archive matched
  277 source hashes at `6b728d9d`, the driver, six binaries including
  [matched products](joined25.md), release manifest and 323 events.
  All 23 PNGs matched the recorded hashes. Eight show private inspection
  and focus return, 11 show the Live workflow and four show [held styling](style25.md).
  Five caption crops came from the eight inspection PNGs.
  The receiver matched the exact 960 × 600 image-only plane, Pause
  without redraw and deliberate return.

## After integration

Repeat those three cases with [record-review](reading25.md). All four
passed on the joined source at `b961e247` in
`gm-window25/build/evidence/native/run-0si91E8y`. The independent archive
check covered 282 source files, the binaries, 507 events and 44 PNGs.
Keep `portrait-room25-join1` and `portrait-room25-join-proof2`.
The first archive check expected a different case order. The driver
runs Records first. Only the expected sequence in the external check
changed.

## Compare with UX-81

Open `dec28/visual/sheets/intro-compact25m.jpg` and
`intro-{anon,name}-gm25l.jpg`. The latter pair uses [retained art](introduction25.md#compare-the-actual-artwork)
and a resize event at 1600 × 1000. Both walks passed at `489026c1`
before the narrow-overlay fix. See `intro-mounted25l` run `run-QLksi9WO`
and `confirm4`. The supplemental fixture samples five interior glyph
points per caption. Two earlier samples hit antialiasing at this scale.
All 14,097 pixels per caption region matched the independent solid-color
or bounded edge checks. Same-position image-only resets were identical.
Across different vertical origins the GM previews differed by one channel
step in 40 of 272,034 samples for image only and 55 for the public name.
Player bytes matched exactly.

The heading is clear. The editor portrait still carries less visual
weight than in [UX-81](../docs/design/ux-live.md#ux81). Check the record
page composition separately. Repeat on an awake Mac, with VoiceOver and
an independent [projector observer](../docs/architecture/display.md).
