# What history survives reopening a campaign?

[Architecture](README.md) · **Session Undo and bounded Activity.** [Retained Activity](../../pkg/history/history.blood) survives within limits. Undo and Redo survive a client reconnect to the [same owner session](save.md#commit-protocol) and end on package close, owner restart or epoch change. A visible change need not be reversible, and hiding it does not revoke Undo.

## One journal, different lifetimes

Keep current records, one durable change journal, the Activity cutoff and a separate receipt table in the campaign's local bsqlite database. The owner keeps reversal data in memory. No second Activity log. [Public samples](live-delivery.md) leave no journal entry. One changed release uses the same history as a private edit. Undo and Redo cannot publish or revive a gesture.

### Historical access

**Proposed storage.** To enforce [per-value history access](audit.md#filter-before-paging), store the visibility classification and policy version for each changed object, field and reference on **each side** in the same transaction. Use the old policy for the old value and the new policy for the replacement, even when one edit changes both. Retain enough information to evaluate access at each revision, including after deletion. Count it in the journal budget and discard it with the group.

Require historical permission and current permission. A later grant cannot expose an earlier secret. If either check is impossible, withhold the value and any revealing comparison. These private checks are independent of [projector eligibility](presenter.md#private-construction).

### Retention budgets

| Consumer | Provisional limit | On expiry |
| --- | --- | --- |
| GM Activity | Latest 500 committed groups or 16 MiB | Show only the newest retained journal suffix above the cutoff. Apply human/agent filters afterward. |
| Undo and Redo combined | 100 groups or 32 MiB | Drop oldest complete reversals and release their asset references. Never rebuild from Activity. |
| Sync journal | 1,000 revisions or 32 MiB | Prune oldest whole transactions. A cursor missing any required revision gets [explicit resync](sync.md#subscribe-without-a-gap). |
| Retry receipts | Entire history epoch | Preserve the [original result](save.md) independently of all three limits. |

Measure before fixing these numbers. Stop at the first count or byte limit. Count encoded metadata and changed values, including both sides of note deltas. A small pin move may cost under 1 KiB, while replacing 100 KiB of unrelated text can require about 200 KiB. These are estimates. Compact ranges need a matching base for [cache application](sync.md#subscribe-without-a-gap). Retain readable, authorized before and after values for any offered comparison. A version alone cannot reconstruct them. An oversized group cannot leave a partial comparison or reversal. If only the reversal exceeds its limit, flag unavailable Undo. If the journal cannot retain a group, Activity also loses that group and sync needs a snapshot across the gap. Losing Activity alone leaves Undo and sync intact.

[Token drags and fog strokes](map-edits.md#commit-and-reverse),
[layer edits](map-layers.md#guard-each-change),
[terrain strokes](terrain.md#commit-or-cancel) and proposed
[structural edits](#structural-map-edits) require a complete reversal at
admission. Reject before commit if it cannot fit. Test the general
oversized-group behavior in [J1-H.5](journeys.md#j1-history-controls)
with a different command.

### Which reversal does the GM confirm?

`history.status` lists retained keys in order. The [desktop](../../pkg/desktop/history.blood) requests `eligibleOnly: true` so the [owner](../../pkg/history/history.blood) skips stale version guards in either direction. A newer version with identical content still conflicts. Confirm one explicit key at the reviewed head and owner generation. Recheck all guards and constraints on submission. Reject a stale selection without substituting another target. Bind every GM entry point to this rule, including [Plans reversals](../audit/settings.md#reversal). Distinguish field-local text Undo and optional local arrangement history from campaign Undo. Only the campaign action submits a reversal. Never consume it for a [layout operation](workspaces.md). [J1-H.1](journeys.md#j1-history-controls) covers the sequence.

For private layers and terrain require [scoped authorization](map-access.md)
for each reversal through either client, including every part of a group. Recheck locks, target identity, membership, media and
version guards. Reversing a lock changes only that setting. Reversing
content never restores permission to publish or a prior review.

## Structural map edits

Structural reversals stay on the trusted GM channel, even when an ordinary client can undo unrelated map edits. Proposed [Apply](map-apply.md#apply-once) retains exact before and after parts, links, fits, protected details, patches and media references in one reversal. Undo the selected edit and its repairs together without regenerating art or restoring a whole map. Redo uses the same recorded choices. Each successful reversal is a fresh guarded commit with its own retry key.

Recheck affected versions, dependencies and occupancy against the state being reversed. If a shop now relies on that path or a token occupies a returning footprint, show the conflict and refuse the whole reversal. Offer a separate corrective plan. Preserve unrelated work. Neither reversal changes Live, restores an old approval or erases what players saw.

## Old map images

Store digest references in edits. Budget unique old map bytes separately from metadata and note deltas. Ten distinct 20 MiB maps can retain 200 MiB even with tiny move records. Do not keep old images solely for replay. Use the [current geometry check](follow.md#agent-activity-and-map-replay) before drawing. Never collect bytes needed by current records, active reversals, presentation, plans, in-flight readers or backup work. A replay digest alone does not pin the file.

In [GM Settings](../../pkg/gmactivity/view.blood), **Remove unused artwork** requires confirmation. The [owner](../../pkg/engine/media.blood) computes the current live references in its serialized queue. Backup and restore require exclusive access. Permanent removal may include unattached uploads. There is no automatic retry or ordinary CLI collection command.

For [independent artwork](map-assets.md#originals-and-placed-copies) count
each use, including both states of a retained reversal. Pin tile and texture
versions required for [synchronization](sync.md#saved-artwork) through journal
expiry. Protect new installs until their outcome is known. Recompute live
references after recovery before offering confirmed orphan cleanup. A
failed install must never release another copy's bytes.

For proposed structural edits retain the bytes required by adopted definitions, placed parts and patches. Pin existing media while a pending plan reads it. Release that claim on discard or expiry. A catalog hit alone never imports media.

## Settings → Campaign → History

Offer both controls here only. Keep them out of Activity and the [ordinary CLI](rpc.md#catalog-boundaries). Serialize them with owner commands. Neither changes campaign content, revision, epoch, receipts, drafts or player output.

- **Clear Activity** persists the current head as an inclusive visibility cutoff for this campaign and epoch. Hide covered rows, cues and comparisons, including detached inspectors. Keep any pinned list open with its filter intact. Apply the cutoff to all filters, replay and late deliveries, including after reconnect or reopen. Invalidate affected [history query](audit.md) cursors and checkpoints. Leave sync and active Undo/Redo intact. Explain that this hides entries. It cannot securely erase journal data, backups or other copies.
- **Clear Undo/Redo** discards both session stacks and releases only their asset references. Preserve Activity, its cutoff and the journal. Neither control directly deletes media.

Next → [Commit guards](save.md) · [Map replay](follow.md#agent-activity-and-map-replay) · [History checks](journeys.md#j1-history-controls)
