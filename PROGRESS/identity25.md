# How does an NPC keep its place in Records?

[Progress](README.md) · [Q05](../docs/architecture/matrix.md#q05) · [J2-U.7](../docs/architecture/workspace-checks.md#editors)

**Expand changes the picture in place. Edit reveals its controls.**
Both preserve the title, text, caret and scroll position. Keep one
[private inspection](portrait25.md) action on the visible saved
record. Any editor's draft of that NPC blocks it. Changing the image
or eligibility cannot publish or change the paused frame.

## Repeat with a private Map split

Use [UX-26](../docs/design/ux-editors.md#ux26) and
[UX-27](../docs/design/ux-editors.md#ux27). Fit Briar Glen, zoom
once, select Mara Venn beside the Map and load the synthetic 187 × 256
portrait. Use a paused local Presenter with reviewed Next. Press
Expand, Compact, Edit and Done. Check the anchored notes, consistent
Map, unchanged saved rows, paused bytes, reviewed bytes and zero
deliveries. Check the compact directory return and a wide record.

- The [image slot](../pkg/gmforms/portrait.blood) preserves aspect
  ratio. It keeps the full artwork visible. The compact form groups
  the picture with the heading. Wide NPC records limit reading width.
- In a short enlarged pane keep access to status, return and the
  scrollable draft. In another pane edit the same NPC. The first pane
  must lose Show portrait until the draft is resolved.

## Linux offscreen

Debian 13 x86-64, Blood 0.0.25, Rune at 1×. Source
`349b3484ed3a89003356c45ab2f49eabb208f142` passed 27 form and layout
tests. The heading shifted on the prior compact test. Fixed placement
now holds at 420, 578, 1180 and 1810 pt. A separate test at
`fcc798e2181c67f19637fb151ebac14427de2f68` checked the second pane.
The wrapper passed check, lint and all 101 selected tests across
`pkg/gmforms` and the desktop portrait, presentation, appearance,
preview and Activity host suites. See
[portrait checks](../pkg/gmforms/portrait_tests.blood).

Independent review accepted the private comparison at 1180 × 760
and 1600 × 1000. Local evidence in `dec28/visual/mara-identity25b`
includes the fixture, four layouts and a 14-frame MP4. Compare
`visual/sheets/mara{26,27}-identity25b.jpg` and
`studio/identity25-{width-green2,other1,wrapped1}.log` under `dec28/`.
This synthetic thumbnail and in-process Presenter do not establish
[UX-81](../docs/design/ux-live.md#ux81), live owner delivery,
Mac input, VoiceOver or physical projection.

## Loading the image

A 99 pt image stayed small even with the whole editor available.
At `7f00bed7` the 1180 pt check failed. The first size correction
passed but review caught a shift when the thumbnail arrived. The
[loading test](../pkg/gmforms/portrait_tests.blood) reproduced it
at `d1fcecc9`. Reserve the same column before decoding, fit the full
texture within it and keep room for the notes. Wait for the saved
thumbnail before enabling Show portrait.

On `9cb5d993672a1f0aa499d3bea19cd6608f36fb83` the same Linux host
passed 28 focused form and layout checks. The title and body kept
their exact bounds through loading. The 1180 and 1810 pt fixtures
check aspect ratio and portrait and body height. The wrapper passed
check, lint and 117 selected tests.

See `dec28/studio/record-scale25-` logs `red1`, `green1`, `red2`, `green2`
and `wrapped1`. Compare `dec28/visual/sheets/mara26-loading25c.jpg`,
`mara26-scale25c.jpg`, `mara27-scale25c.jpg` and `mara81-width25c.jpg`
with `dec28/visual/mara-scale25b/recording.mp4` (14 frames).
Independent review covered the split and wide Records views. The
[open inspector](caption25.md#artwork-comparison) needs a separate check.

## Mounted note selection

After the image, alias and approved name [private checks](portrait25.md),
change the note and extend the selection one character to the left.
Activate Expand, Compact, Edit and Done via Rune. At each step
[compare](../tests/gm/portrait.blood) the actual field focus, selected
range, body bounds and scroll with the initial unsaved draft. Keep
Show portrait unavailable, output stopped and the owner at revision 2.
[Reopen](../tests/native/portrait_window.blood) with the release owner.

On Debian 13 x86-64 with Blood 0.0.25 and build `63790566`,
`scripts/test.sh --trial gm-offscreen --case portrait-private`
passed at `8762a025`. Separate verification matched the dirty build
inputs to that snapshot and the pinned SDK (1,538 files), six
binaries and driver. In `run-LpjMZ1BZ` the 1180 × 760 captures
kept the same lower pane across five note states. The test image
grew from 138 to 183 px wide and returned twice. The earlier five
preview crops passed the pixel check. Ten driver checks passed.
See `dec28/studio/portrait-adapt25-{walk2,check3,driver2}.log`.

This does not show pointer or VoiceOver behavior, native resizing
or an audience frame. Repeat on the [Mac](../tests/native/mac-comparison.md).
