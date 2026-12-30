# What changed on Map?

[Progress](README.md) · [Private editors](arrival26.md) · [Acceptance](../docs/architecture/map-art-checks.md) · [Scoped operations](../docs/architecture/map-access.md#scoped-map-checks)

**Map remains one private canvas.** The Map application code from
`78d28d61` matches the combined build `b6d4667b`. These focused runs
used Blood 0.0.26 and synthetic fixtures on Debian 13 x86-64. Mac
behavior and physical projector output require separate tests.

## Input and pixels

- **[12](../docs/design/README.md#d12), J2-M.7.** Wide labels, grips,
  visibility and lock actions share a 51 pt row. Compact rows share
  their background. A tint and check distinguish the selected row.
- **[13](../docs/design/README.md#d13), J2-M.8.** Show the selected
  texture and a chooser for actual sources. The fixture has one texture.
  The active brush, Size and Softness tracks stay visible. Pointer input
  changed 144 px to 72 px at 60% softness. The brush rings changed.
  The menu exposes Review. Opening the menu grants no publication rights.
- Compare the seven `village26e-*.jpg` sheets in
  `dev-evidence/dec28/visual/sheets/` with the drawings and clips.
  Originals, the headless test and input hashes are under
  `dec29/visual/village26e/` at fixture `c9f4be43`. Rune used llvmpipe
  at 1×, 1600 × 1000 and 940 × 600. Independent review found no remaining
  clipping in those states after fixing invisible tracks, tight spacing
  and white row backgrounds. The private shell and tabs remain visible.

Use `scripts/blood test --engine native` on [scale](../pkg/gmmap/scale_panel_tests.blood),
[stroke](../pkg/gmmap/stroke_tests.blood) and [rail](../pkg/gmmap/wide_palette_tests.blood)
tests. `studio7-map.log` had 101 passes, a stale scene and a moved input
refusal. `studio8-map.log` at `3eed20fb` passed all ten affected tests
after invalidating on scale change and cloning reused input. The stroke
check compares samples across a seam at two zooms during a pin refresh.
It uses a local cache change. **J2-M.9** has [dense tree](../pkg/gmmap/dense_stack_tests.blood)
and [hit](../pkg/gmmap/nested_hits_tests.blood) checks. Mac memory, latency,
cold and warm redraws and power still need measurement.

## Save and reopen

Run `scripts/test.sh --trial gm-offscreen --case map-setup --case watermill`.
For logs below use `dev-evidence/dec29/blood26/joined/` beside the checkout.
These focused runs used [release build 87671215](joined26.md).

- **J1-G.3.** [The setup walk](../tests/native/map_setup.blood) imports
  a 56 × 26 PPM, groups the grid and two linked markers, types beside
  Map and switches to Records before Save. The first run stopped at the
  row comparison. The owner had correctly changed three reverse links.
  The corrected driver checks those versions, unrelated rows, note,
  reopened state and source bytes. `driver3-setup.log` passed directly
  at `22708f16` with window `bd82b469` in `run-vssZIs4X`.
  [Rejected files](../pkg/gmmap/grid_reopen_tests.blood) and [alignment](../pkg/gmforms/grid_reopen_tests.blood)
  have separate checks. Repeat alignment in the visible reopened app.
- **J1-M.10–11 and J2-S.11.** `wave3-mount.log` at `70b9025e` passed
  five walks in `run-RMZ7ja3X` including [Watermill](../tests/gm/mill.blood).
  Compare CLI and GUI reorders, cancellation, locks and the unsaved note.
  `yard2.log` at `e7bce55b` passed `service --case map-art` including
  [nested grants and reversal](../tests/native/map_art.blood). Separate
  [read scope](../tests/native/read_cut.blood) and in-flight revocation.
- **J1-M.13–14.** `ident3.log` at `ff1d774f` passed `media --case png-identity --case asset-uses`.
  Check original retry after restart and refusal after copy restore.
  `fault2-unit.log` at `5da5f9ac` passed 19 tests including [rollback](../pkg/engine/art_tests.blood)
  and [stroke refusal](../pkg/engine/terrain_tests.blood). Repeat
  [populated tile restore](../tests/native/stroke_fork.blood), exact
  output and alpha edges separately.
