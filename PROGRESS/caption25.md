# Does a caption choice keep keyboard focus?

[Progress](README.md) · [Q61](../docs/architecture/matrix.md#q61) · [J3-V.6](../docs/architecture/live-checks.md#introduce-an-npc)

**Focus stays on the chosen caption while the private image loads.**
The [inspector](../pkg/desktop/inspection.blood) hides Stage and the old
pixels until the replacement is ready. It blocks changing choices during
that request. [Repeated activation](../pkg/desktop/presentation.blood)
cannot submit it twice. Escape cancels and returns to the trigger.

## Repeat the checks

Use [matched products](joined25.md) with Blood 0.0.25 on Debian 13
x86-64. Run `scripts/test.sh --trial gm-offscreen --case portrait-private --case portrait-live`.
Inspect the 1180 × 760, 1× software-rendered Rune window and
[check the receiver](introduction25.md) separately.

- In the [stopped walk](../tests/gm/portrait.blood), wait for the rendered
  “Output off” state before sampling. A mounted button alone let the
  probe sample an unfinished frame on `aa5f5b05`.
- In the [Live walk](../tests/gm/introduce.blood), start on Close. Tab
  across Image, Name and Alias. Shift-Tab to Name. Only Enter opts in.
  The focus loss reproduced in `1fe5c48a` and a
  [scene test](../pkg/desktop/presentation_tests.blood) on `2905b991`.
  Verify the name privately, press Escape, reopen image-only, then
  stage, review and publish the anonymous image. Pause, review the
  return and Resume. Stop clears the output.

## Evidence

`3e20c8a2` passed both walks in
`gm-window25/build/evidence/native/run-MW61DhF0`. Matched 277 sources,
six binaries, the driver and 236 events including 45 Live player
observations. Checked 19 private captures, three exact swaps and ACKs,
a Pause fence without redraw and the final blank. The focused run on
`aa5f5b05` passed 35/35. The driver passed 10/10. Retained
`dec28/studio/caption-keys25-` logs `trace1`, `unit1`, `unit2`, `trace2`,
`run3`, `confirm1` and `driver1`.

## Artwork comparison

The [same supplemental art substitution](introduction25.md#compare-the-actual-artwork)
passed both walks in `dec28/visual/intro-mounted25d/evidence/native/run-cHPpY21J`.
Confirmed the private name and image-only delivery, with 42 Live player
observations. Compare `dec28/visual/sheets/intro-name-gm25d.jpg` to
[UX-81](../docs/design/ux-live.md#ux81). The Records photo is too small
and part of the heading sits behind the floating inspector. The [width and loading check](identity25.md#loading-the-image) now
covers the editor at rest. Retest with the inspector open at compact
widths before accepting its placement.

Repeat on an awake Mac with VoiceOver. Qualify [audience pixels](../docs/architecture/display.md#live-map-checks)
on an independent physical display.
