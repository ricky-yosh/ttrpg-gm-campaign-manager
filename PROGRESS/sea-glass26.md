# How close are the current offscreen views to Sea Glass?

[Progress](README.md) · [Mounted trials](mounted26.md) · [Design authority](../docs/design/revisions.md) · [Native comparison](../tests/native/mac-comparison.md)

**The illustrated map and session retain a readable two-pane composition.**
For the later [Layers and Terrain retake](inspectors26.md), use the new panel measurements.
The earlier Linux comparisons below leave differences in map fit, compact tool
density and the size of the side panel. They cannot qualify the native UI.

## What to compare

- **Q09, [01](../docs/design/README.md#d01).** Compare `chooser26b-new` and
  `chooser26b-open`. The name field, folder controls and distinct campaign
  actions fit at 940 × 660 and 620 × 540. Also checked failure messages
  and long names. Recents, gallery and Continue remain exploratory.
  [Create and reopen](../docs/architecture/journeys.md#j1-mac-editing)
  through the actual launcher and Finder remains open.
- **Q05, Q59, [UX-08](../docs/design/ux-workspaces.md#ux08) and
  [UX-29](../docs/design/ux-editors.md#ux29).** Compare `town26b-fit` and
  `town26b-read`. Fit leaves margins above and below the whole map.
  Zoom brings the artwork to the pane edges. The read state keeps serif
  headings and links, with a wider notes pane than UX-29. This replay
  starts split. It cannot prove target previews, interactive resize or
  the [Map notebook placement](map-note26.md).
- **Q16, Q59, [UX-59](../docs/design/ux-workspaces.md#ux59).** Compare
  `town26b-close` and `town26b-small` at 1600 × 1000 and 940 × 600. The
  three choices stay grouped and the safety strip remains visible. The
  compact Map uses more toolbar rows. The reference chooses Save & close.
  The captured walk chooses **Cancel**. The draft and active editor
  survived. The held frame stayed unchanged. Check the [other outcomes](choices25.md)
  and visible Mac interaction separately.

## Retained evidence

Linux x86-64, Debian 13, Blood 0.0.26, `d830f6f2`, synthetic Rune at 1×
for the comparisons above. Under `../dev-evidence/` use
`dec28/visual/sheets/<name>.jpg` and its hash list. The `26b` sheets
use the same inputs as the original sheets with duplicate sizes removed.
Independent Luna review included the launcher and split views.

Use `dec29/visual/chooser26a/` and `dec29/visual/canvas26c/` for the
fixture sources, input manifests and original frames. Play the 20-frame
`canvas26c/recording.mp4` against the retained UX-59 clip. Frames 12–15
show the decision and 16–19 return to the draft. Timing includes frame
readbacks. Two earlier replays stopped on stale locators. The last uses
the current toolbar and session prose paths. Source assertions remain
intact. See `dec29/blood26/joined/{chooser26a,canvas26a,canvas26b,canvas26c}.log`.
