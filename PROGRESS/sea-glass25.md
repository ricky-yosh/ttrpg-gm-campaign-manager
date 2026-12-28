# How do the recovered surfaces compare on Rune 0.0.25?

[Progress](README.md) · [Earlier stills](sea-glass-trials.md) · [Mac procedure](../tests/native/mac-comparison.md)

**Offscreen evidence only.** Synthetic [Linux Rune](rune-linux.md) windows
on the [Debian host](blood25.md) used 1× rendering. For each take
in `dev-evidence/dec28/visual/`, retain `inputs.json`, the fixture,
source and PNG hashes, and original frames. Review `sheets/*.jpg` beside
their source images. Each sheet’s text file identifies the source,
state, dimensions and hashes. Motion takes also retain `frames.tsv`
and `recording.mp4`. Readback forces redraw and supplies no power,
native motion, VoiceOver, display or audience credit.

## Activity

**Q21, Q22, Q58.** `a758719a`, take `activity-joined-1`, 49 frames,
sheet `activity-joined`. Compare [UX-41](../docs/design/ux-activity.md#ux41)
at 1380 × 840 during private typing. In the mounted keyboard regression
Tab to revision 2, insert revision 3 and press Space. Inspect the
original revision without retargeting the control or losing composition.
See `join25-q21-inspect1.log` (3/3) and `join25-focus1.log` (51/51).
Retest the integrated header, clipped replay and detached hosts.

## Map

**Q22, Q58.** `097d8f5d` has the same tree as take `map-25a`
(`d0fb75e6`). Compare the [single pane](../docs/design/ui-images/workspaces/v3-09-single-map-pane.png)
with `map-canvas-a` and `map-compact-a`. The drawing extends under
the floating tools. Secondary orientation controls open on demand.
The take includes 19 frames. Two regressions initially retained Follow
geometry across lost access. Refuse the private overlay and details
while blocked, shielded, isolated or stale. See `map25-isolation-red.log`
and `map25-green1.log` (98/98). Repeat after workspace changes.

## Launcher

**Q09.** `820473f9` has the same tree as `chooser-25a` (`d94b6824`).
Compare `chooser-a` to [01](../docs/design/README.md#d01) for creating
and reopening. Keep the private folder list, name and inline recovery
visible. The gallery and recents remain exploratory. At 500 × 360 and
double text size a long name wraps over several lines. Verify scrolling,
focus and native composition on Mac.

The earlier pointer check targeted a row while the chooser still
displayed its pending state. Wait for the actual row and check the
hit target before the click. A separate failure left Create active
during preedit. Sample the active Rune composition before submitting.
See `chooser25-{base,ime-scene,ime-runner,green}.log`. Mounted checks
passed 4/4 and the focused selection 17/17.

Next → [Records and workspace controls](windows25.md) · [Matrix](../docs/architecture/matrix.md#q58) · [Native comparisons](../docs/architecture/verification.md#ui-completion)
