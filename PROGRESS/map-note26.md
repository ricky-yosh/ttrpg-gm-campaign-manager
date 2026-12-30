# Can Records and Map share one unsaved note?

[Progress](README.md) · [Q05](queue.md#q05) · [J1-G.3](../docs/architecture/journeys.md#j1-mac-editing) · [Design 20](../docs/design/README.md#d20)

**One private draft survived navigation and resize. Only Save changed the campaign.**
The Linux trial covers the note portion of J1-G.3. It leaves image import,
grid, linked markers, replacement refusal and alignment after reopen pending.

## Repeat with disposable records

Run `scripts/test.sh --trial gm-offscreen --case map-note` with matched
builds on Linux. Follow the [window walk](../tests/gm/linked_save.blood)
and [owner checks](../tests/native/linked_save.blood).

1. Start from **At dusk.** in Records. Type **Cross the ford.** and
   select the last character. Search for Map and open Notes. Expect
   one note, the same selection and the original saved version.
2. Append a space and **Wait** beside Map. Resize from 1180 × 760 to 960 × 660
   and 1380 × 840. Type **!**, hide Notes and return to Records.
   Focus and caret survived resize. The original private row, links,
   session and campaign revision were unchanged through both checks.
3. Select Save. Expect one human edit to just that note. Reopen Notes,
   then restart the release owner. The CLI read **Cross the ford. Wait!**
   at revision 2. History retained the change. Undo and redo were empty.

## What was observed

On Debian 13 x86-64-v3 with native Blood 0.0.26 and offscreen Rune,
test tree `3163c7a9` used `--dev ../gm-blood26/build/dev` and
`--release ../gm-blood26/build/release` from [d830f6f2](joined26.md)
(build 87671215). Run `run-lOEcCtY5` passed with 37 interactions and 11 captures.
See `dev-evidence/dec29/blood26/joined/map-note1{,-bound}.log` and
`dec29/visual/notebook26/` beside the checkout.

At 1× the full-height right column takes space from the canvas.
The [reference clip](../docs/design/ux-videos/encounters/20-take-live-notes.mp4)
uses a small floating card. Compare `dec28/visual/sheets/notebook26-wide.jpg`
and `notebook26-small.jpg`. Retain explicit Save. Formatting, pinning and
autosave remain exploratory. Keep visual acceptance open and repeat with
`--trial gm-visible --case map-note` on an awake Mac. This walk has
no concurrent edit or audience. See [private sync](observation25.md).
