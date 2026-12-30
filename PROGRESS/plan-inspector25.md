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

## Can Tab reach the actions?

At 940 × 680 with 2× text, Tab used to leave Review when the summary
filled its viewport (`plans-sheet25f`). The [GM window](../pkg/desktop/plan_focus.blood)
now scrolls to the requested control and rechecks the same focused host,
editor, input and authority before moving focus. A disabled Apply has a
readable reason and no Tab stop.

- [Rune test](../pkg/desktop/plan_focus_tests.blood) on `c2f25837` passed
  both directions through Review, New junction, New building, Set plot
  and New brush. Check exact focus, visibility, draft and no request.
  Six stale conditions blocked a delayed focus change. Use the
  [graphics inputs](rune-linux.md#reproduce) with
  `scripts/test.sh pkg/gmauthor pkg/gmstyle pkg/desktop`. See
  `dec28/studio/plan-keys25-{long7,long8,wrap9}.log`. The first direct
  run reported missing Linux WindowHost headers and failed the
  `EV_FOCUS` assertion at line 88. The configured retest passed and
  the wrapper passed 201/201.
- In `dec28/visual/` compare `sheets/plans-ink25k.jpg` with
  `plans-sheet25k/recording.mp4`. Luna checked the focused action
  and the disabled reason (`plans-ink25k-review.md`). The 25-frame
  sequence on `8c0272ce` uses
  the same application code, before the longer form tests. The
  offscreen fixture exercises the inner focus step. It does not test
  the outer physical route guard.

## Integration with Undo

The mounted walk on `8b120351` stopped at a visible “Plans 1”.
A duplicate accessibility value left the wrapping button unnamed.
The [control regression](../pkg/gmstyle/controls_tests.blood) failed
on `7c475e79`. Keeping the derived name and selection flags passed
270/270 on `58f80e82` with the four packages above.
`gm-window25/build/evidence/native/run-9KJKygQR` passed all six
`gm-offscreen` cases with the [joined products](joined25.md#build-identity).
The [Plans walk](plan-reversal25.md) still refused revisions 3, 5 and
7 and reopened at 9. `dec28/studio/join-plan-keys25-{run2,proof2}.log`
covers 302 source hashes, 251 interactions and 92 PNGs across the
six cases. See also `wrap-name25-{red1,wrap2}.log`.

Native Mac comparison, VoiceOver, live IME and physical player checks
remain open. No new publication path or acceptance status.

Next → [Map review](../docs/architecture/map-apply.md) · [UI evidence](../docs/architecture/verification.md#ui-completion)
