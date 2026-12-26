# How does the GM arrange private work?

[Architecture](README.md) · [Q59](matrix.md#q59) · [Studies](../design/ux-workspaces.md) · [Current shell](../audit/shell.md)

**One campaign can have several private workspaces.** Arranging them is local to the GM. It never changes campaign records, revisions, Activity, campaign Undo or player output. The [current page switcher](../audit/native.md) is partial evidence only.

## Keep identities through a layout change

- A workspace owns an ordered nested tree. A split owns an axis, child order and divider bounds. A leaf is a pane with ordered tabs and one active tab. Each tab owns an editor instance with a stable ID independent of its row, ordinal, pane, workspace or native host. One tab in one pane is valid. Use different IDs for split, pane, tab, editor and [window lifetime](windows.md).
- All instances read the same [committed cache](sync.md#protect-the-draft). Keep each editor's own selection, scroll anchor, camera, zoom, tool, draft base, unsent text, submitted key and caret. A move carries the same instance. Detach, switch and return preserve each editor’s camera and focus target. Only the GM’s direction can move focus between editors. Never raise an unrelated host. An explicit second view gets its own buffer. A successful Save in one is incoming data to every other. Keep conflicting local bytes even when both tabs name the same row. Never clone an in-flight edit.
- Use one Map implementation. Several deliberate Map views can have different cameras. A passive edit refreshes only its actual subjects. [Show on Map](follow.md#agent-activity-and-map-replay) reuses one destination in the current context. A replay cannot create a second editor for each click.

## Navigate and change shape

Let the GM configure exactly one navigation edge at a time. Left and right use a retractable rail. Top and bottom each use a dedicated horizontal row. Give every user-selected icon a readable, accessible name even while collapsed. Keep global command search and compact Live safety controls accessible. No cross-workspace pinning. [Pinned Activity](follow.md) stays in its workspace. A [detached window](windows.md) has a single home.

The GM can switch or create workspaces, split either way, resize a nested branch, move a tab or pane, select overflow tabs and close. Preview a target without reparenting it. On acceptance validate the whole proposed tree, editor ownership, permissions and current host geometry, then replace the layout in one local step. Remove empty branches. Preserve unaffected divider positions. On Escape, invalid destination or lost drag capture restore the untouched layout and original focus. Offer keyboard equivalents. Never commit or discard marked text to make a move work. Defer an incompatible move until composition resolves.

**Maximize / Restore Layout** fills the current host's workspace with the selected pane above stationary siblings. Keep the underlying tree, tab order, measured bounds, draft and saved layout. Exclude covered controls from input, traversal and accessibility. Toggle back to exact bounds if the host is unchanged. After resize recompute from retained proportions and minimums without losing a pane. Expose both commands in search and by shortcut. The chord remains proposed. **Focus mode** independently reduces chrome. **OS fullscreen** changes the native host. Neither reparents editors, hides safety controls or implies the other. See [UX-13](../design/ux-workspaces.md#ux13), [57](../design/ux-workspaces.md#ux57) and [66](../design/ux-windows.md#ux66).

Next → [Detach and restore](windows.md) · [Layout trials](workspace-checks.md) · [Visual language](visuals.md)
