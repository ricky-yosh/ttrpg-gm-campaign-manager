# Which Sea Glass changes reached the running window?

[First comparison](sea-glass.md) · [Q58](../docs/architecture/matrix.md#q58) · [Mac comparisons](../tests/native/mac-comparison.md)

**Partial, private Linux evidence.** On December 27 UTC the native
Blood 0.0.23 engine drove [offscreen Rune](rune-linux.md) on Debian 13
x86-64 with synthetic fixtures. These are separate **pre-integration**
captures. The private evidence root is `dev-evidence/resume/` beside
the checkout. It contains the named logs and `visual/review.html` for
side-by-side review. Each take in `visual/` holds its snapshot SHA,
source hashes, test input and PNG digests. For each motion
take, compare `recording.mp4` and `frames.tsv` with the approved clip.
Readback forces repaint. Neither native animation timing nor player
routing can be inferred from these recordings.

## Activity and replay

**Q21, Q22, Q58.** Compare [arrival-1](sea-glass.md#activity-recording)
with `arrival-2`, `c07084b4`, 1380 × 840, 49 frames. The two mounted
cases passed (`visual-arrival-2.log`). Independent review compared the
stills and recordings against [UX-40 and UX-41](../docs/design/ux-activity.md#ux40)
and [replay 24](../docs/design/README.md#d24).

- The serif heading, pin and Close now share a row when space permits.
  Follow and Reduce motion stay quiet. The incoming committed row leaves
  the active notes selection in place. No action moves the camera on arrival.
- Inspect precedes Show on Map. The inspected row and two historical
  endpoints have distinct cues. Replay and “Back to previous view” are
  separate actions. Return restores the selection with the draft intact.
  The fixture checks held Live, reviewed Next and no delivery.
- The switch keeps its name, checked state and focus through Space at
  200 and 232 logical points scaled by 1 and 2 (`activity-role-2.log`,
  12/12 overall). Keep retained identifiers when an authorized historical
  label is unavailable. Never substitute a newer record name.

Repeat with the real CLI, keyboard navigation, both Follow states,
restricted access and a detached view. The recorded arrival used the
incremental sync reader with a synthetic reply.

## Private Map

**Q22, Q54, Q58.** Compare the [initial village](sea-glass.md#village-comparison)
with `palette-2`, `e7fe2e19`. The three mounted cases passed with their
original deadlines (`visual-palette-2.log`). `palette-1` timed out on
the narrow sequence and has no pass. Use the [single-pane reference](../docs/design/ui-images/workspaces/v3-09-single-map-pane.png)
and [UX-28](../docs/design/ux-editors.md#ux28).

- At 1600 × 1000, the top of the canvas moved from y=230 to 110. The
  artwork still fits the original camera. Idle symbols retain the pale
  backing. More no longer reserves an almost empty full-height column.
- The 19-frame sequence opens More and changes tool orientation in a
  three-pane workspace without changing its tree, active editor, camera
  or held output. Compare `zoomed-fit.png` and `zoomed-ready.png` for
  two deliberate GM zoom actions. Opening More does not crop the map.
- At narrow widths, More must still expose hidden tools with Layers open.
  The regression failed before the fix (`palette-layer-red.log`). After
  fixing the layout the 11 checks in `palette-layer-2.log` included a
  typed terrain name retained through resize and orientation change.

**Follow-up from visual review.** The full-width canvas is close to the
reference. The narrow pane preserves the entire landscape image, leaving
space above and below until the GM zooms. Keep that choice with the GM.
The popup needs clearer tool names and access to applicable artwork tools.

**Safety remains separate.** A drag released over the floating bar failed
the no-edit check in `f5735dab` (`palette-cover-red.log`). At `df5448f2`
25 focused checks passed (`palette-cover-1.log`), including cancellation
and hidden marker comparisons. At `63a8006c` all 26 passed
(`palette-cover-2.log`), including measured control bounds at three
scales. The recording predates those guards.
Repeat on the joined tree and check [Live](../docs/architecture/live-checks.md),
[artwork](../docs/architecture/map-art-checks.md) and the real player display.
