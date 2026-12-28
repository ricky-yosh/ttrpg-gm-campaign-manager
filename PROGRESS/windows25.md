# How do Records and workspace controls behave together?

[Progress](README.md) · [Earlier Sea Glass captures](sea-glass25.md) · [Cases](../docs/architecture/workspace-checks.md)

**Linux offscreen evidence only.** These separate increments use the
[Debian host](blood25.md) and synthetic fixtures. Paths below are relative
to `dev-evidence/dec28/`. Compare each capture revision before reuse.
The [Mac pass](../tests/native/mac-comparison.md) is open.

## Records

**Q05, Q56, Q58, Q59.** `fc335b14` matches the tree in
`visual/records-25f` (`f3ce3d24`). The five checks captured linked cards,
dismissal, conflict comparison, a detached field and pinned Activity.
The [host](../pkg/desktop/hosts_activity_tests.blood) now uses the private
chrome surface. Compare `records-25c` to `records-25f` at 400 × 420,
1.5× text and high contrast. The dark background had hidden the status
and the saved identity was clipped. The full accessible labels survive
the compact title and Pin button. See `detached25-contrast-red.log`
and `records25-set2.log` (108/108).

The earlier `a92b1f5c` take `records-25a` also captured 49 frames of
typing and Activity. Use `sheets/records-*-a` under `visual/` to inspect
the directory, editing, reading and comparison before the detached fix.
For the combined header, Map and picker see the [walkthrough](#combined-walkthrough).

## Session strip

**Q21, Q26, Q58, Q60.** `c1669784` matches `visual/chrome-25b`
(`6e3689de`). Compare `live.png`, `live-menu.png` and `live-large-menu.png`.
The primary safety actions keep text at 2×. When Blank superseded Pause, the
[GM preview](../pkg/desktop/view.blood) still displayed the previous
frame. The [regression](../pkg/desktop/chrome_bounds_tests.blood)
now hides both images and waits for confirmation. Pause alone retains
the approved frame. See `studio/blank25-cached-red.log` and
`studio/chrome25-scope2.log` (112/112). This checks controls and
[response ordering](../pkg/desktop/presentation_tests.blood), without
qualifying delivery to a projector.

## Tabs and close

**Q03, Q16, Q58, Q59.** `6d6e238c`, `studio/tabs25-broad2.log` (102/102).
The [tab tests](../pkg/desktop/layout_items_tests.blood) measure insertion
midpoints with the Close slot. Mounted checks cancel a split resize
and reject delayed closes after remount, lost access, changed drafts and detached focus.
The first grouped-save fixture bypassed form start guards. The corrected
test types through mounted fields and inspects the exact outgoing
rows. A sibling draft stays out of the write. See `studio/tabs25-parked{,2}.log`.

`visual/tabs-25b` (`f7ef9a38`, same app source) covers the four edges,
tab group, ratio readout and dirty marker at 1180 × 760 and 940 × 600.
Close uses the smaller window with 1× and 2× text. Use `sheets/tabs-*-b`. The earlier draft sheets confused
still numbers with motion IDs. The corrected prompt names the committed
record. Its footer placement still differs from [UX-59](../docs/design/ux-workspaces.md#ux59).
The overflow still shows the trigger. Exercise [UX-61](../docs/design/ux-workspaces.md#ux61)
through opening, choosing an existing tab and returning to its draft.

## Combined walkthrough

**Q05, Q16, Q26, Q58, Q59.** `0fdc01b8` combines those three
increments with [Map](sea-glass25.md#map). The graphics selection
`scripts/test.sh pkg/gm* pkg/desktop pkg/launcher pkg/routing cmd/launcher`
passed 372/372 in `windows25-full-rune.log` with five lint advisories.
The separate contextual menu patch is outside this revision.

The synthetic
`visual/canvas-25a` fixture opens adjacent panes, adjusts zoom,
reads and edits a session, presses Close and cancels. In each of 20
captured frames the [held-frame assertions](../pkg/desktop/appearance_tests.blood)
verified exact Live and reviewed Next bytes with zero deliveries.
The draft survived the close decision and reflow to 940 × 600 at 2×
text. See `stills.sha`, `captures.sha` and `recording.mp4`. The 1600 ×
1000 sheets `split-{fit,session,close}-a` separate the fitted camera
from the two zoom steps. The latter crop too tightly for a direct
comparison. The adjacent directory also leaves less space for the
session than [UX-08](../docs/design/ux-workspaces.md#ux08).

Next → [Session reflow and placement](choices25.md) · [Comparisons](../docs/architecture/verification.md#ui-completion) · [Window recovery](../docs/architecture/windows.md)
