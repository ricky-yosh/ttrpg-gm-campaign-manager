# Did the Blood upgrade change mounted GM interactions?

[Progress](README.md) · [Upgrade](blood26.md) · [Workspace checks](../docs/architecture/workspace-checks.md)

**The eight synthetic walks passed on Debian 13 x86-64.** The reviewed
split, Maximize, restore and navigation states kept their composition.
Japanese marked text still showed missing glyphs on Linux. Keep native
appearance, IME and [accessibility](../tests/native/mac-comparison.md) open.

## Reproduce

Use [offscreen Rune](rune-linux.md#reproduce) at 1× with the products in
[the transition check](transition26.md). At `bfd6a80b`, Blood 0.0.26,
build 59941599, run `scripts/test.sh --trial gm-offscreen` with one
`--case` for each name in order. Use only the driver's disposable fixtures.

- `workspace-path` and `maximize` kept the notes selection through
  switching and resizing. The ordinary CLI edit appeared privately.
  Restore returned to the dirty split. Shift-Left and marked input kept
  anchor 16 and caret 15 at 1180 × 760, 960 × 660 and back.
- `link-rename`, `link-unlink` and `link-delete` kept focus and accepted
  the next character. `record-review` and `link-return` exercised a rewatch,
  an obsolete reply, a guarded decision and returning to a draft.
- `held-style` changed the shared radius from 6 to 10 in Map and Records,
  then just Compare to 4. The local change affected 182 pixels in the
  button corners. The [held player](style25.md) received no frame from
  those changes or the CLI pin move.

## Compare the observations

From the checkout, compare `build/evidence/native/run-3uxfYf6f` with
[0.0.25](inspect29.md) `../gm-join25/build/evidence/native/run-8EkeSFm5`. The 91 paired captures differed
at 65,837 of 80,556,000 pixel positions. Across 297 interactions, excluding
timestamps and PNG digests, six [quiet cue](../pkg/client/follow.blood)
flags and one pointer coordinate differed. In each `events.jsonl`
subtract `atMs` at “Wait for revision 2” from the first key after
`max-small`. The cue differed at 2,696 ms (104928177 − 104925481)
versus 1,066 ms (96135630 − 96134564), on opposite sides of the
2,000 ms cue plus 150 ms fade. The same hover
target moved by half a point. These runs cannot isolate performance.

In the sibling `../dev-evidence/` directory see
`dec29/blood26/window8-{proof,compare,vfr}.log`.
`dec29/visual/{maximize26,rail26}/` contains clips assembled from 27
and 16 samples held until the next observation. Inspect
`dec28/visual/sheets/` takes `mark26`,
`rail26`, `split26` and `max26` against [UX-08](../docs/design/ux-workspaces.md#ux08)
and [UX-13](../docs/design/ux-workspaces.md#ux13).
The fixture is a low-detail map. Compare layout separately from artwork.
Navigation alone cannot prove [moving a pane](../docs/design/ux-workspaces.md#ux16).

Next → [Map and editor checks](../docs/architecture/journeys.md#j1-save-and-reopen) · [Native qualification](../tests/native/mac-comparison.md)
