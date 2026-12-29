# What happens to a drag after Escape?

[Progress](README.md) · [Q59](../docs/architecture/matrix.md#q59) · [J2-U.2](../docs/architecture/workspace-checks.md#workspace-changes) · [Keyboard moves](nested26.md)

**Escape clears the target and restores typing while the pointer is down.**
Rune releases capture on button up. The later release over the map cannot
move the tab. A new drag to that same edge creates one split below Map.

## Debian 13 x86-64, Blood 0.0.26

- Reproduce with [the mounted walk](../tests/native/README.md),
  `scripts/test.sh --trial gm-offscreen --case workspace-path`.
  In `run-Ylz0Yycv` at `d7e6dd37` and `run-4nxAvAW0` at `0414d620` the
  [driver](../tests/gm/workspace_targets.blood) used the same `d830f6f2`
  release owner and CLI (build `87671215`). Each synthetic walk recorded
  140 interactions and 45 PNGs. The player stayed stopped at every capture.
  Reopening found revision 1.
- The first probe incorrectly required pointer release on Escape.
  [Both phases](../tests/gm/workspace_walk.blood) now check capture, target,
  tree and selection. Dropping keeps the same focused search and range
  0–4. In World, find the hidden session among eight tabs. Returning
  restores the draft and selection 0–19.
- The combined snapshot passed 90 desktop and 11 driver checks.
  Running `workspace-path`, `record-fields` and `record-review` together
  produced 263 interactions. All 76 PNGs matched the separate workspace
  and [proposal](fields26.md) runs byte for byte (`nest11-paired-trace.log`).
  [Desktop tests](../pkg/desktop/layout_move_tests.blood) swap an entire
  two-tab pane and reject a queued Return after its destination disappears.
  They check paused Live and reviewed Next with zero deliveries in process.
  See `dev-evidence/dec29/blood26/joined/nest11*.log` beside the checkout.

## Visual limits

Compare [UX-10](../docs/design/ux-workspaces.md#ux10), [17](../docs/design/ux-workspaces.md#ux17)
and [61](../docs/design/ux-workspaces.md#ux61) with `dec28/visual/sheets/dock26a-*.jpg`
and `dec29/visual/dock26a/observed.mp4` under that evidence root.
The clip holds actual observations to the next sample. Independent review
found crowded tools on short maps and weak direction cues on the drop
target at 1180 × 760. At 940 × 660 the synthetic unbound tabs repeat
Records. Check distinct named peers and assistive navigation separately.
Repeat the [visible walk](../tests/native/README.md) on Mac with paused Live,
different sizes, text scale and reduced motion. Native fidelity remains open.
