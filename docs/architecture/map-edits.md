# When does a map gesture become an edit?

[Architecture](README.md) · **Accepted live gestures, unverified.** Preview tokens and fog locally. Release sends one guarded [JSON-RPC command](rpc.md#wire-contract) per changed gesture. One accepted token move or batch of changed fog rows gets one revision and one Undo entry. Neither publishes.

For new GM artwork, [layer operations](map-layers.md#choose-an-edit-target)
commit on explicit action. [Terrain](terrain.md#commit-or-cancel) commits a
changed stroke on release or explicit finish. Neither changes a fog cell,
pin, token, grid or encounter. The live tools below remain independent.

## Building and road edits

In the proposed [Map workspace](map-authoring.md), releasing a building or finishing a road stroke requests a private comparison. Show affected parts, protected details, reconnections and conflicts. Only [Apply](map-apply.md) commits the reviewed group. Enter a group to revise a part or sample an existing stretch without opening another Map. Keep the following live controls independent.

## Preview and release

Keep the preview local to the GM view. Capture the target ID, map, geometry and read/write versions at the start. Coalesce paints without losing the brush path. Before submission, cancel on Escape, capture or connection loss, invalid release or no net change. Save and Stage never include previews. After submission, reconcile an uncertain outcome [by key](save.md#failure-semantics). Qualify [sampling and snapping](map-checks.md#gm-gestures) before choosing defaults.

- **Token.** Move a local ghost. Release submits the final destination. The owner rechecks map membership, bounds, snapping and placement rules against the guarded geometry. Discard a rejected preview and show the current position. Never silently apply an old drag to a new grid.
- **Fog.** Use a fixed reveal or conceal value per stroke. Sample the brush in the map's fog raster, independent of display zoom and tabletop grid. Deduplicate touched cells and remove those already at the requested value. Send maximal sorted spans `[row, firstColumn, exclusiveEnd]` of changed cells in one JSON command. A [dense binary mask](../research/fog-payloads.md#adoption-test) is a research candidate only. Raster dimensions and transform belong to the geometry guard. A single fog version keeps conflicts simple. A later stroke on that layer invalidates an older base even across disjoint cells.

## Commit and reverse

**Add concealed fog** sends one guarded creation. The [private client](../../pkg/client/drafts.blood) tracks the key and new row until the receipt and change feed agree. It creates no editor draft. A rejected request can be retried without leaving an inaccessible record. After uncertain I/O, look up the original key before allowing a retry. Other drafts stay untouched.

Use the [owner commit protocol](save.md#commit-protocol), including receipt lookup before version checks. Reject unchanged destinations, empty edits, malformed, overlapping or out-of-bounds spans and cells already at the requested value. Validate sorted maximal runs and bound their total area before expansion.

Admit these gestures only if the [request](rpc.md#wire-contract) and its complete inverse fit their respective limits. Otherwise ask for a smaller gesture before writing anything. Never split a release into independent commits. See [history limits](history.md#one-journal-different-lifetimes) for other commands.

Preserve exact before/after values for the changed cells or token in one journal group and one session reversal. Send these changes through [normal catch-up](sync.md#subscribe-without-a-gap) against the matching base. Reuse the image and untouched map records. Undo and Redo restore those values as fresh guarded commits without rerunning brush sampling. Reject a changed target or geometry. An unrelated note survives. Reversing a change still advances versions. It cannot restore a [stale Next approval](presenter.md#serialized-transitions). [Expiry and clearing](history.md) still apply.

## Apply a remote pin move

Apply the [committed group](sync.md#committed-changes) once. Refresh the real pin and hit targets in the open Map. Invalidate both footprints and affected labels, reuse the unchanged image and preserve editor state. While typing, [Follow](follow.md#one-rule-for-every-target) permits only a quiet cue even with both cells visible. Preserve a conflicting local draft for explicit resolution. A move can invalidate Next. It cannot change Live. [Safety stops](presenter.md#idle-and-reconnect) still blank the projector.

Next → [Map checks](map-checks.md) · [Alternatives](../research/live-map-updates.md) · [Matrix](matrix.md#live-maps)
