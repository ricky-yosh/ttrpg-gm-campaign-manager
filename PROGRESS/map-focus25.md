# When can Map hide the private workspace controls?

[Progress](README.md) · [Focus and Maximize](../docs/architecture/workspaces.md) · [J2-U.3](../docs/architecture/workspace-checks.md#workspace-changes)

**Focus can fill the private window with a single Map when output is
off.** Use the [exit at upper right](../pkg/desktop/focus_map.blood) or
Escape to return. Command search and quiet Activity stay available.
Cancel a search or gesture first. Keep IME input, layout and camera.
Live, paused output, review, recovery, notices and dirty-close actions
keep their usual controls. Maximize and OS fullscreen remain separate.

## Debian 13 x86-64 · Blood 0.0.25

`scripts/test.sh pkg/gmmap pkg/desktop` passed 251 tests on `75215c2e`
with existing lint advisories. The [three Focus tests](../pkg/desktop/focus_map_tests.blood)
cover the exit, input and safety guards. Check Blank and Stop at
960 × 660 at both text scales while paused with reviewed Next.
See `dec28/studio/focus-map25-{wrap6,names6}.log`.

At `c8543ad5`, `scripts/blood test --engine native pkg/desktop -k UX-57`
passed all four checks. The added test types at 940 × 600 with 200%
text, checks the command, result and exit bounds, then clicks Exit.
See `focus-map25-test7.log` for the minimum-size rerun.

## Compare UX-57

[Reference and clip](../docs/design/ux-workspaces.md#ux57) ·
`dec28/visual/sheets/solo-focus25c.jpg` at 1600 × 1000. The first
exit was too small. The retake uses a 212 × 42 target at default
scale. Compare `focus-sheet25c/recording.mp4` and
`verify-focus-sheet25c.log` under the same visual directory.

The synthetic Rune run checks the tree and output state through
ten steps including press, restore, search, 960 × 660 and 1840 × 1160.
Also inspect `focus-sheet25d/recording.mp4` at `c8543ad5` for the
smaller window and enlarged type with reduced motion and high contrast.
Both recordings use runner capture intervals and padded frames.
No native latency, Mac fullscreen, VoiceOver or projector credit.
Run [the Mac checks](../tests/native/README.md#visible-private-editing)
and repeat these gestures in the native host.
