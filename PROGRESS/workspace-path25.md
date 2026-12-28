# Can Prep change where I left my notes?

[Progress](README.md) · [J2-U.2](../docs/architecture/workspace-checks.md#workspace-changes) · [Workspace studies](../docs/design/ux-workspaces.md#ux01)

**The same selection and focus returned after switching workspaces
and changing the navigation edge.** The [walk](../tests/gm/workspace_walk.blood)
selects a dirty line in World, creates Prep with the Book icon, opens
and zooms Map, switches twice and tests all four edges. It checks
the selected accessible name, one distinct navigation strip, both rail
widths, editor IDs and the zoomed camera. The [driver](../tests/native/workspace_walk.blood)
compares owner state and reopens the campaign with only the CLI seed.

## Debian 13 x86-64, Blood 0.0.25

`scripts/test.sh --trial gm-offscreen --case workspace-path` passed on
`964628f0` with matched `849ba037` products (release 63790566). Run
`gm-qual25/build/evidence/native/run-n469zb44` contains 49 interactions,
16 frames at 1180 × 760, 1×, and the release reopen at revision one.
The caret and anchor stayed at 19 and 0. The two return images matched.
Checked 1,541 inputs, six binaries, driver, trace and PNGs. See
`dec28/studio/space-nav25-{proof3,driver3}.log`. Ten driver tests passed.

Compare `dec28/visual/sheets/rail-{left,wide,right,right-wide,top,bottom,stack}-25a.jpg`
with v3-01–06 and A2. Keep the separate rows. Independent visual review
of `rail-{picker,create,icon}-25a.jpg` found that replacing the workspace
with gray loses context. Preserve the private canvas behind an inert
scrim where safe. The [studies](../docs/design/revisions.md) do not
authorize templates or color settings.

J2-U.2 remains pending for nested splits, movement, overflow, cancellation,
paused Live, assistive input and visible Mac comparison. Repeat with
`scripts/test.sh --trial gm-visible --case workspace-path` on an awake Mac.
