# Can the GM read a private map change in a short split?

[Progress](README.md) · [J2-U.7](../docs/architecture/workspace-checks.md#editors) · [Undo](../docs/architecture/history.md#structural-map-edits)

**Plans now uses the same Sea Glass controls as the rest of Map.**
The [inspector](../pkg/gmauthor/panel.blood) wraps the change summary,
keeps the current map available for comparison and lets the GM reach
later offers. Only the proposal side can offer Apply. The short
[Map strip](../pkg/gmmap/draw.blood) keeps the private review hint in
view. Move by keyboard, load artwork or encounter an error and the
corresponding instruction takes priority. The picker remains in More.

## Debian 13 x86-64 · Blood 0.0.25

- `47b8fc7b` reproduced the clipped hint at 882 × 268 with 2× text.
  Its bottom was 238 pt in a 113 pt viewport. The [bounds test](../pkg/gmmap/tools_tests.blood)
  now checks the hint, keyboard motion, unavailable imagery and More.
- `6b55b85a` passed 268/268 in `scripts/test.sh pkg/gmauthor pkg/gmstyle pkg/gmmap pkg/desktop`.
  [Offer checks](../pkg/gmauthor/author_tests.blood) inspect actual messages,
  including Reject and the selected digest. The four existing desktop
  advice messages remain. See `dec28/studio/plan-ink25-{red5,wrap7}.log`.
- Compare [D15](../docs/design/README.md#d15) with the synthetic Briar
  Glen inspector in `dec28/visual/sheets/plans-ink25a.jpg`. That earlier
  `54fb5122` comparison has nine checked Rune stills. The split slider in
  the reference belongs to [proposed work](../docs/architecture/matrix.md#q41).
  The GM compares on one canvas with decisions in the inspector.

Luna checked the layout and flagged keyboard access below the fold.
The compact keyboard walk, native Mac comparison, VoiceOver and physical
player checks are separate. No new publication path or acceptance status.

Next → [Map review](../docs/architecture/map-apply.md) · [UI evidence](../docs/architecture/verification.md#ui-completion)
