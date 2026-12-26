# How does an open GM window stay current?

[Architecture](README.md) · **Private catch-up in the beta.** The [GM worker](../../pkg/gmdata/worker.blood) applies remote commits without taking focus or replacing unsent edits. The [draft cache](../../pkg/client/drafts.blood) keeps local edits separate from the latest committed version. A data reconnect cannot restore or control [player output](presenter.md#idle-and-reconnect).

## Subscribe without a gap

- The owner processes `state.watch(after)` at one queue barrier. Register the subscriber, capture head H and return the contiguous journal suffix through H, or an explicit `resyncRequired` with a consistent snapshot at H for a missing, future, expired or wrong-epoch cursor. Install a different epoch only after confirming the restored campaign and isolating old drafts. Use a snapshot for first attach. Buffer later hints until the baseline is installed. Fence responses by connection generation and package identity.
- Apply ordered after-images and tombstones as complete transactions. Validate the base before applying a delta. If missing or mismatched, discard the incomplete group and request an explicit resync. Advance the cursor only with the cache. Ignore duplicates. For hint 21 at cursor 20, pull `changesSince(20)` through the returned head. Pull on any gap too. Use the same resync rule on retention loss. A full subscriber queue forces disconnect and catch-up, never silent loss.
- Check head every five seconds while connected and on focus so even a missing final hint is detected. On transport loss show stale status, retain drafts and suspend submission. Reattach through watch, reconcile pending keys via receipts, then enable writes. A new owner nonce requires a new subscription. A changed campaign or epoch isolates old drafts for manual recovery and forbids old submissions.

### Large replies

Return one bounded [JSON-RPC result](rpc.md#wire-contract) per request. A watch, pull, oversized record or single large [Activity group](history.md) returns a first part and an opaque continuation. Request each later part with `state.continue` under a fresh RPC ID. Bind all parts to the original transfer, authenticated connection, package, epoch and fixed head. Recheck access before each delivery. The CLI and GM worker join record and Activity parts before returning a result. Raw stdio clients join `data` themselves. If clear or retention overtakes a pending Activity read, discard it on `history.expired`, check head and restart pagination.

The beta uses 1 MiB frames and a 30-second transfer deadline. A read or replay fits one 32 MiB page. A [snapshot](../../pkg/sync/snapshot.blood) can use two pages, split at whole rows in ID order. Count `index`, `count` and `bytes` per page. Missing `page` and `pages` mean page zero of one. A nonempty continuation at the end of a page requests the next page under the same deadline. Check all sizes, ordering, row identities and head fields before swapping the cache or cursor. Discard incomplete transfers and watch again from the last installed cursor. Keep drafts intact.

The [owner checks the post-state](../../pkg/engine/commit.blood) against the same page plan before committing, including Undo and Redo. A refusal records no receipt or revision. For an older package above both pages, stay stale and stop automatic retries. Back up the closed package first. Use direct `get ID` reads to inspect known records on a disposable copy. A guarded edit can reduce the package to a readable size in one transaction. Keep the original. [Hardware and latency qualification](../research/codec-wire.md#challenge-both-endpoints) remains open.

The [old pull journal](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/crates/campaign-core/src/campaign/state_events.rs) illustrates bounded history. Push reduces idle polling latency. Unlike [SQLite data_version](https://github.com/sqlite/sqlite/blob/master/src/pragma.c), a durable application revision identifies a semantic commit and supports replay. Database file watching cannot say which edit landed.

[Transient public gestures](live-delivery.md) never enter watch or catch-up. Apply a committed release once through the usual stream. Receiving that event cannot grant permission to redraw the player.

## Committed changes

Keep hints small. The private journal read returns typed changes with campaign, epoch, revision, operation key, origin channel, declared actor type (human, agent or unknown), target kind and ID, changed field and committed before/after values. For a pin move include map ID, both coordinates and a geometry version covering the coordinate system, grid and map transform. A CLI can be operated by a person. Treat the actor label as a declaration for filtering. It proves no identity or permission. Missing attribution is unknown. The GUI chooses [how to show the difference](follow.md) from visibility, motion settings and Follow preference.

Keep [Activity visibility](history.md#settings--campaign--history) independent of the sync cursor. Send the cutoff with watch and head checks. Propagate a clear to connected GM views even when the campaign revision is unchanged. Reconcile a missed clear on the next successful check. Never lower the cutoff within an epoch on a late reply. Apply covered revisions to the cache normally, suppress their comparisons and discard stale cues and comparison responses. Recheck retention and access before displaying historical details. A cutoff never creates a sync gap.

Drive comparisons once per applied change, never from pending requests, hints or replies alone. Rejections produce no committed activity. An uncertain reply waits for committed evidence. On initial attach or reconnect, apply everything through watch head H quietly, including retained history. If revisions were missed, show one dismissible status in private Activity even with Follow off. This status is separate from edit entries. Show only the recovered range above the cutoff or, on snapshot replacement, a history gap warning and the new head if above the cutoff. For fully hidden ranges say only “Up to date” or “Resynced from snapshot”. Refresh any existing summary on clear. Never reconstruct comparisons from a snapshot. Resume live cues only for new revisions beyond H. Clear old comparisons on campaign or epoch change.

## Previews and ordinary proposals

Refresh or retire [link previews](link-previews.md#resolve-against-one-committed-state)
with the committed view. A [private offer](record-proposals.md#reconnect-and-recover)
can change while the content head stays fixed. Refresh its authorized inbox
separately. A notice cannot advance watch, start Follow or conflict with a
draft. Only an accepted edit joins the normal feed. Compare an overlapping
local draft with that commit using [the same recovery rules](#protect-the-draft).

## Saved artwork

Install the full [stack change](map-layers.md#guard-each-change) or all
[tile references](terrain.md#commit-or-cancel) with the matching cursor.
Fetch visible tile bytes separately under the same authorized identity
and recorded versions. Recheck access, generation and current need before
display. Never mix revisions or allow hits on stale pixels. Invalidate
affected regions and selections together. On an unavailable version, retire
late replies and resync. On denied access, clear protected content. Keep
unrelated drafts and the camera in place. Cancel invalid private gestures locally. Fence any affected [public gesture](live-delivery.md#cancel-fence-or-stop) through the owner. Apply [per-use access](map-access.md) even to cached or deduplicated sources.

## Proposed map updates

An agent can offer [a private plan](map-apply.md) for inspection. Keep that notice separate from committed hints, the cursor and Activity. Fetch current plans on request and revalidate them on reconnect. No forced tab switch, focus change, camera move or automatic [Follow](follow.md) replay.

After Apply or reversal, install the complete group with its changed parts, road pieces, joins and removals. Refresh affected hit targets and old and new footprints together. Preserve unrelated working strokes and notes through journal replay or snapshot replacement. Mark overlapping plans stale and keep local intent for re-planning. Never combine an old proposal with a new base silently.

## Protect the draft

At 20 the GM types in session S. CLI operation k9 changes NPC n7. At 21 refresh its name and linked summaries in place. For this live change and for same-epoch catch-up, including full snapshot replacement, preserve S’s bytes, base version, input composition, focus, caret, selection, scroll and route. Keep the camera for unchanged geometry. Restore no stale overlays.

Apply a committed change once to the shared cache and refresh every authorized [editor instance](workspaces.md#keep-identities-through-a-layout-change). Index draft, submitted value and return point by editor and campaign identity. Never overwrite a sibling draft for the same row. On access loss close comparisons, revoke preview handles and shield affected buffers from display or submission pending reauthorization. A layout restore cannot replay commands.

Track submitted text and operation key separately. On matching receipt advance the draft base to the committed version, preserving later keystrokes as dirty. Reconcile any intervening external changes against that base.

On a dirty record keep base, local text and incoming version separately, even on deletion. Mark conflict, show comparison and require explicit discard, save as new or rebase against the new version. Never auto-apply. Neither inspection nor cache replacement stages or publishes anything.

Next → [CLI contract](rpc.md) · [J2 acceptance](journeys.md#j2-observe-an-agent) · [Service checks](service-checks.md)
