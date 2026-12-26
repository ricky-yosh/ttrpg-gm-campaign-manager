# When is an edit saved?

[Architecture](README.md) · **Durable commits required. [bsqlite qualification](gates.md) pending.** Typing stays local until explicit Apply or Save. Submit the intended edits together and wait for a receipt. Exclude unrelated drafts and [gesture previews](map-edits.md#preview-and-release). Never report a pending or uncertain save as successful.

Use the pure Blood `pkg/bsqlite` engine through the campaign’s `pkg/storage` adapter.
Only the elected [owner](owner.md) may open the live `campaign.db`.
Keep the handle private and serialize reads and writes. Bind values with
[typed parameters](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/bsqlite/README.md#library-api). Record the
journal mode, sync settings and filesystem for each durability trial.
A successful query or a returned row alone cannot establish durability.

Follow [writer admission](migration.md#format-and-compatibility) on open.
On a clean last writer close, [bsqlite can checkpoint committed frames](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/bsqlite/README.md#file-access-and-limits)
and remove `-wal` and `-shm`. Preserve any sidecars that remain with the
database, especially after an interruption. Only the engine may retire them.

In this release `PRAGMA foreign_keys` defaults to off for each connection.
If a schema relies on SQL foreign keys, enable and verify enforcement
before starting a transaction. Changing this setting within a transaction
has no effect. Independently validate campaign links and membership rules.

## Commit protocol

1. Scope a client-generated operation key to campaign and history epoch. After [authorization](rpc.md#catalog-boundaries), check the durable receipt **before** revision checks. An identical canonical command returns the original result even with a new RPC request ID. A changed command under that key fails. Retain key, request digest and result for the epoch independently of change-feed pruning.
2. Require expected versions for the read/write set, including collection guards for membership changes or absence. Validate intent against current records inside the serialized transaction. Return conflicts with current versions. No blind retry or last-writer-wins.
3. For new media, bound and hash bytes, write a temporary file, flush and install immutably by digest within the package, then flush directory metadata before referencing it. Never overwrite referenced assets. Failed transactions may leave orphans. Follow the [asset retention rules](history.md#old-map-images) before collection.
4. In **one bsqlite transaction** write validated rows, updated entity versions (retain deletion tombstones), the next contiguous campaign revision, a private change entry with affected IDs, before/after values and [historical access information](history.md#historical-access), and the receipt. Require durable commit settings proven for that build. Emit success and wake subscribers only after commit. A rejected transaction advances nothing.
5. After commit, keep a self-contained reversal for eligible groups in the [bounded session history](history.md), independent of journal pruning. Undo targets a retained command in this session. If affected versions still match its post-state and constraints hold, commit the inverse as a new guarded edit with fresh versions. Redo inverts that undo under the same checks. Refuse overlapping changes or expired history. Independent edits survive. Neither operation rewinds the cursor or publishes.

The session lasts from [owner open to package close](owner.md). A client reconnect to the same owner preserves the stacks. Closing the campaign, restarting the owner or changing epoch empties both. A standalone CLI invocation that leaves no owner running therefore leaves no Undo. A retried receipt never recreates a reversal.

Commit each confirmed [layer change](map-layers.md#guard-each-change) or
changed [terrain stroke](terrain.md#commit-or-cancel) as one group. Guard
the target and [caller rights](map-access.md) again after preparing immutable media. Bind retries to the original scope. Verify [canonical bytes](source-art.md#one-immutable-source) before referencing an install. Commit all changed tile
references together. Exclude ongoing strokes from other saves. A reopened
map needs the saved bytes and versions, never a replay of pointer events.

For proposed [structural map edits](map-apply.md#apply-once), Save excludes unaccepted work. Apply installs any new immutable media before referencing it and commits the placement, changed links and dependent fixes together. A crash cannot leave a moved building with half its repairs. Reopen from accepted records without running a generator.

### Ordinary record proposals

The [private offer lifecycle](record-proposals.md#save-once) has its own
idempotent transactions. It never advances the content revision by itself.
Only explicit acceptance closes the offer and commits the reviewed edit
in one transaction. Ordinary Save excludes pending offers. Keep pending
payloads out of exported history and diagnostics. Apply the same exclusive
recovery rules to both kinds of transaction.

## Failure semantics

On a storage error with an unknown commit outcome (`storage.unknown`), stop serving requests, close the handle and reopen under exclusive ownership. On ambiguous I/O or a lost reply, suspend dependent edits. Look up the key through the authorized owner in the same epoch after earlier work settles. A matching receipt settles the outcome, even if Undo has since expired. Only a confirmed absence after recovery permits resubmission of a still-valid command. An unreachable owner, denied lookup or failed integrity check leaves the outcome unknown. Never replay across restore.

After [format admission](migration.md#format-and-compatibility), let the qualified engine recover including sidecars. Recheck schema, integrity, links and required media. Check that each revision above this epoch’s baseline through head has a matching receipt even after journal pruning. A missing optional replay image only limits the comparison. Quarantine validation failures before advertising a writable owner. Offer a validated independent backup if available. Never silently initialize an empty campaign.

Prompt before discarding dirty drafts on close. Unsubmitted drafts can be lost in a process crash. This trades keystroke recovery for a clear commit boundary. The [historical explicit save and recovery paths](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md) show why memory-only success is insufficient for short-lived clients.

Next → [Package upgrades and restore](migration.md) · [Recovery checks](storage-checks.md#recovery-and-media)
