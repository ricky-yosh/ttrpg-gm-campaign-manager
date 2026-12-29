# What do the Sea Glass comparisons show?

[Progress](README.md) · [Build and test results](finish26.md) · [References](../docs/design/README.md) · [Native comparison procedure](../docs/architecture/verification.md#ui-completion)

**Inspect the private GM and the receiver separately.** On Debian 13 x86-64
the synthetic Rune fixtures used `a3545220`, Blood 0.0.26 and llvmpipe
offscreen. Extract `Campaign-GM-Sea-Glass-a3545220.zip` locally and
open `index.html`. The gallery contains 97 side-by-side comparisons,
six paired GM and receiver sheets and 30 recordings. The clips hold each
sample until the next one. Portrait timing uses file writes. Live timing
uses driver receipt. Neither measures frame rate. These captures provide
no visible Mac, VoiceOver or physical audience result.

## Where to look

- **Q05, Q09, Q31, Q56.** [01–04, 36–37 and UX-26](frames26.md).
  Open a folder with the keyboard, search the full-width directory,
  switch between reading and editing a linked NPC and compare the two
  private puzzle boards. In `records` inspect `record-key-card`,
  `record-mill` and `record-thread` for scoped previews. Illustrated
  recents, directory filters and bespoke fields remain exploratory.
  In `art` the GM cancels cleanup, handles a stale review, then sees an
  unconfirmed removal warning. The Map image survived. Verify native
  hover and assistive technology on Mac.
- **Q21–22, Q36, Q57 and Q59.** [Activity](../docs/design/ux-activity.md)
  and [workspaces](../docs/design/ux-workspaces.md). Compare the CLI
  change during typing, Show on Map, Back, field review, nested splits,
  Maximize and reopen. The reopened synthetic layout restored exact
  pane bounds with output off. The named preset dialog in UX-58 remains
  proposed. Field review uses a private card to keep the editor visible.
  D20’s note floats in the illustration. Here it docks beside the Map
  and keeps the same private draft in Records.
- **Q17–18 and Q58.** In `t05-hold-mounted` the shared style changed
  7,922 pixels across Records and Map. Only the corners of Compare
  changed for the local override (182 pixels). The reconnect trace went
  from revision 21 offline to 1,023 on catch-up. Both paths retained
  their input and gave the paused receiver no new frame.
- **Q54–55.** [12–14](inspectors26.md). Inspect Layers and brush controls
  above the canvas. The compact placement inspector scrolls. Page Down
  and Tab reach its lower controls. The wheel and pointer walk cancels
  a preview without placing the image. In the mounted Watermill run,
  `t05-mill-mounted-b` checked 13 screenshots and 65 color samples.
  It used the observed opaque interiors because the blended road edges
  changed the ratio assumed by the first readback.
- **Q26, Q35, Q60–61.** [UX-50, 52, 73, 77 and 81](../docs/design/ux-live.md).
  Compare Move, Reveal, Pause and Blank against ordered receiver images.
  In `t05-live-pixels`, `pressed` marks brush contact. The
  [safety control](../tests/gm/gesture.blood) fires at `terminal`.
  No gesture swap followed either activation.
  The paired gesture traces use 4 × 4 RGB frames. They cannot establish
  how a ruler, token or reveal boundary looks on a second screen.
  The two portrait traces matched the expected 960 × 600 RGB buffers
  for image only and approved alias, then restored the original map.
  `t05-portrait-bytes` checks synthetic colors, leaving across-table
  legibility open.

## Recheck the evidence

`scripts/test.sh pkg/gm* pkg/desktop pkg/launcher pkg/routing cmd/launcher`
passed all 528 selected checks (`t05-gui.log`).
Use [the offscreen setup](rune-linux.md#reproduce) with the [matched build](finish26.md).
For each run below, pass one `--case` per name in order to
`scripts/test.sh --trial gm-offscreen`. See `completed-steps.tsv` in the
checks archive or each local manifest. Keep `watch-pressure` and
`watch-overflow` [on hold](scope26.md#six-pending-requirements). No passing credit for either.

The first 14-case run `run-A7Eronnz` stopped after ten successes
while starting the owner for initiative. Temporary space fell to 160 KiB. No error
number was retained. See `t05-mount-desk` and `t05-capacity-start`.
We split the same selections into groups of at most seven with unchanged
tests and deadlines. Initiative passed in `run-kSyIuHok`. Only complete
runs count.

| Group | Run | Cases | GM images |
| --- | --- | ---: | ---: |
| Records | `run-PGWVQ6D8` | 7 | 80 |
| Workspaces | `run-kSyIuHok` | 7 | 159 |
| Map and portraits | `run-UyP8bG9i` | 6 | 66 |
| Artwork | `run-PtTQGV4Q` | 4 | 12 |
| Sync and focus | `run-OVySABBD` | 6 | 33 |
| Sync and idle | `run-k4YUuXUD` | 6 | 23 |
| Live at two scales | `run-mtCprEhy` | 7 | 55 |
| Gestures and cancellation | `run-jSkJRWNH` | 7 | 59 |
| Pause, Blank and edges | `run-yxuxl5Zc` | 7 | 62 |

All 57 distinct cases passed. The 549 PNGs include nine additional
Watermill steps from `3aa6b739` that the original count missed. See
`t05-frame-inventory`. Separately, `run-JRDUEugT` ran `watch-idle`,
`watch-idle-loss`, `watch-control` and `watch-race` together. All four
input digests matched (`t05-shared-input`). These repeats add no cases.

The additional 14 illustrated fixture tests captured 153 PNGs
in separate test workspaces. Their private compositions establish no
CLI, receiver or timing result. See local `t05-slice-*`, `t05-groups-ordered`,
`t05-pagereel-run`, `t05-sheetwalk-run`, `t05-pointer-run` and
`t05-gallery-bundle-all` logs in the [run directory](finish26.md).
