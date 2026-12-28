# What changes behind a maximized Map?

[Progress](README.md) · [J2-U.3](../docs/architecture/workspace-checks.md#workspace-changes) · [Reconnect](reconnect25.md)

**Only the committed pin and a quiet cue changed.** The
[driver](../tests/native/maximize_walk.blood) used the ordinary CLI
against the release owner while a GM had a dirty session beside Map.
Mill stayed offscreen. Revision advanced from 1 to 2. Zoom in kept
keyboard and Rune accessibility focus. Notes returned at character 16.
The player was off.

## Measured on Debian 13 x86-64

- [Walk](../tests/gm/maximize_walk.blood) by command search and shortcut.
  Compare the saved tree, pane placement, zoom and draft. Exclude the
  covered note, tab and divider from controls and accessibility.
  Check Focus separately and repeat with reduced motion. Resize from
  1180 × 760 to 960 × 660 and back. Reopen at 2.
- `db102ada` captured a clipped pane. The backing surface shrank while
  the scene still used the old dimensions. `55dc1ef6` posts the matching
  [headless resize event](../tests/gm/walk.blood). Compare
  `gm-flow25/build/evidence/native/run-{WSslNS4S,wy6twzDC}/max-resized.png`.
  `06fe8aef` checks backing pixels against Rune’s reported scale.
- Blood 0.0.25, [build 81286858](joined25.md#build-identity).
  `scripts/test.sh --trial gm-offscreen --case maximize --case linked-save --case history-window`
  passed all three cases at `06fe8aef`. `run-bERaXJwT` includes
  18 Maximize frames. `dec28/studio/maximize25-{run6,proof6,driver6}.log`
  covers 295 source hashes, 216 interactions, 57 PNGs and 10 driver tests.

Combined tree `35b51bd1` with build `63790566` repeated all three
cases plus `plan-history`. All four passed in
`gm-window25/build/evidence/native/run-Em3CUaDt`.
`dec28/studio/join-maxread25-{walk1,walk-proof1}.log` covers 298
source hashes, 293 interactions and 88 PNGs.

## Compare the artwork separately

For [UX-13](../docs/design/ux-workspaces.md#ux13) compare
`dec28/visual/sheets/maximize-{covered,restored,focused}25a.jpg`.
`maximize-sheet25a/recording.mp4` shows ten actual offscreen states
at 1600 × 1000 on `55dc1ef6`. This separate synthetic Briar Glen
fixture kept a selection, paused Live and reviewed Next intact. No CLI
move in this sequence. The lower chrome and missing exit in Focus still
differ from [UX-57](../docs/design/ux-workspaces.md#ux57).

Run [gm-visible](../tests/native/README.md#visible-private-editing)
on an awake Mac. Native fullscreen, VoiceOver, pointer hit testing,
motion timing and physical player output remain open.

## Resize while typing

Before Maximize, keep Map beside the unsaved Session. Resize from
1180 × 760 to 960 × 660 and back. The editor, text, focus and collapsed
selection at 16 survive. [Click both orientations](../tests/gm/maximize_walk.blood)
in Map. The capture log records focus on the orientation button. Keep the camera and draft
and bring the original caret back on return. The hidden edit, restore
and reopen assertions still apply.

At `ef7fb258` with Blood 0.0.25 and build `63790566`, Linux
`gm-offscreen --case maximize` passed. Run `yJ7Mko9h` bound 1,537
inputs, six binaries and driver. Checked 107 interactions and 22
captures. Ten driver checks passed. Compare the narrow editing surface
with [UX-29 and both UX-28 arrangements](../docs/design/ux-editors.md#ux28)
in `dec28/visual/sheets/adaptive-{compact-note,vertical,horizontal}25a.jpg`.
This uses two panes and synthetic Ford art. UX-29 shows reading mode.
See `dec28/studio/split-input25-{check1,driver1}.log`.

Still open under [J2-U.7](../docs/architecture/workspace-checks.md#editors)
are input ranges and composition, reading position, portrait and
exception states, roster and initiative access and the native Mac walk.

## Joined with link recovery and upload checks

Repeat on matched Linux build `63790566`. In run `7QDChzOH` on
`2db4a6df` the driver identified its checkout by the dirty first
parent. A separate check matched all 1,539 inputs to the joined
snapshot and pinned SDK, plus six binaries and driver. Maximize
passed again. The capture check read both new control names in
keyboard focus after the clicks. [Linked previews](read-card25.md#lose-the-subscription)
recovered from a held reply. A separate watch race installed 24
on generation 2. The driver passed ten checks.

On the same tree, service run `D4CIrPNX` at `df6c55f7` repeated
[both upload orders](paint-cut25.md#two-uploaders) and 31 preview
requests. The trace confirmed 16 scoped CLI calls in the upload
case and checked 386 preview case request/reply pairs.
See `dec28/studio/join-upload-preview25-{walk1,input1,driver1,service1,bound1}.log`.
These results do not qualify a Mac window or physical projector.
