# Which field receives typing after a move?

[Progress](README.md) · [Q59](../docs/architecture/matrix.md#q59) · [J2-U.2](../docs/architecture/workspace-checks.md#workspace-changes)

**The same search field now regains keyboard focus after moving its pane
and then its tab. Closing that tab returns to the selected note.**
The [old walk](workspace-path25.md) checked navigation. A parked selection
alone did not show whether the new view could receive input.

## Reproduce

Run `scripts/test.sh --trial gm-offscreen --case workspace-path` with the
[Debian graphics setup](rune-linux.md#reproduce) and matching owner and
release arguments. The [driver](../tests/native/workspace_walk.blood)
seeds a disposable map and session, checks state after each phase and
compares a release reopen at revision 1 with empty reversal stacks.

The [window](../tests/gm/workspace_walk.blood) splits Prep right and
below, resizes the inner split, visits both neighbors, and selects “Mill”
in Records. Escape cancels a move preview. Compare tab IDs, order and
bounds before and after moving a pane with two tabs and taking one tab
to World. Check the focused field, admitted route, selection owner and
text revision at each handoff. Keep the unsaved note and player output off.

## What changed

On Debian 13 x86-64, Blood 0.0.26, owner `d830f6f2`, build 87671215,
both runs recorded 99 interactions and 35 PNGs at 1180 × 760, 1×.
Use `gm-art26/build/evidence/native/` beside the checkout.

| Window source and run | Accepted pane and tab moves | Clean close |
| --- | --- | --- |
| `a22f72d9` · `run-TAmSBgyN` | Empty focus twice | Empty focus |
| `d964a2ff` · `run-hfkIDbRC` | Search selected 0–4 twice | Private notes selected 0–19 |

The [move](../pkg/desktop/layout.blood) can keep the same editor ID.
[Close](../pkg/desktop/editors.blood) may have activated the fallback
already. Both synchronous paths now restore only an eligible field.
See `../dev-evidence/dec29/blood26/joined/` for `nest2-bound.log`
and `nest3-bound.log`. Window hashes `ef2cc00f` and `85e49334`
share driver `f649e809`. Apply `dec29/checks/nestfocus26.py` from
`gm-art26` to each run ID. Compare `nest2-oldfocus.log` with
`nest3-focus.log` for the same six checkpoints.

## Visual limits

Compare `dec28/visual/sheets/nested26b-{swapped,world,close}.jpg` and
`dec29/visual/nested26b/observed.mp4` under the same evidence root.
The clip holds observed frames until the next capture. It cannot show
every animation frame. The keyboard picker differs from the direct
drag previews in [UX-10–12](../docs/design/ux-workspaces.md#ux10).
The synthetic thumbnail differs from the illustrated reference.
Check pointer cancellation, target loss and [tab overflow](../docs/design/ux-workspaces.md#ux61)
separately. Native Mac fidelity and accessibility remain open.
