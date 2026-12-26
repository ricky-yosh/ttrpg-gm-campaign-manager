# How does a package cross versions?

[Architecture](README.md) · **Native v2.** [Creation and admission](matrix.md#q09) include an explicit copy-only restore of native v1. [Other upgrades](matrix.md#q07) remain proposed. No retired reader is admitted. Use only disposable synthetic fixtures for development.

## Format and compatibility

A new local `.campaign` directory contains a manifest (package format, campaign ID, database path), a local bsqlite database (`campaign.db`) with schema version, history epoch and revision, applicable sidecars, a stable lock file and immutable `assets/`. Cross-check identities. Keep wire version independent. Reject future or unknown formats without writing. Bound reads, reject escaping paths, symlinks, duplicate IDs and malformed assets.

**Create.** Only explicit creation or preparing a fresh sibling provisions a lock. Build a new package with its own identity, epoch and empty baseline in private staging. Validate, close and flush it. Install at an unused name without replacement, then flush the parent. The [old storage code](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/crates/campaign-core/src/campaign/storage.rs#L84-L109) distinguished creation but could create a lock on open.

**Open.** Never create a lock during admission. Inspect the manifest and paths read-only. Under [exclusive ownership](owner.md#hold-ownership), recheck identity and establish the effective schema including sidecars **before any recovery write to the source**. Inspect a private disposable copy of the complete, quiescent package. Preserve `campaign.db` and any `-wal`, `-shm` and `-journal` sidecars together. An uncheckpointed WAL may contain committed changes. Follow [bsqlite’s file access rules](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/bsqlite/README.md#file-access-and-limits) and never mix other database clients into a live package. Refuse admission if safe inspection or exclusivity cannot be established. Only packages with a v2 manifest and matching effective schema proceed to [normal recovery](save.md#failure-semantics). A live open never upgrades a package.

**Writer admission.** Treat campaign files as external input. Confirm the database
exists before opening an existing package. Use [full writer admission](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/bsqlite/README.md#library-api)
on the private copy and again on the admitted database. Use
`Database.open_writer_with_key` or `Database.open_rw_with_key` with a fresh
per-connection `SipKey` from `std.sys.Random`. The unkeyed constructors default
to an all-zero key. Never use the trusted variants for package admission.
They skip full B-tree and freelist checks. Keep [domain validation](save.md#failure-semantics)
separate from file validation.

The [older headless contract](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md#L1895-L1911) describes `campaign.sqlite`, assets, possible WAL and v1–v30 readers. Try a synthetic v30 fixture first because the retired adapter wrote that version. No legacy dialect has qualified. [Format support](matrix.md#open-choices) remains open. Identify each legacy dialect explicitly. SQLite file compatibility alone cannot prove safe admission. Require a qualified reader for each admitted version.

### Native v1 and v2

The [native adapter](../../pkg/storage/state.blood) checks the effective
`PRAGMA user_version` and exact table definitions independently of the
manifest. Both must report the same version. Unknown tables, unsupported
versions, a damaged policy, missing decisions and mismatched receipt links
block admission. Only v2 writers can use the new schema.

| Package | Open for editing | Offline backup | Explicit restore at an unused name |
| --- | --- | --- | --- |
| Native v1 with the four original tables and opaque P6 underlays | Use a restored copy | Byte-for-byte v1 | Fresh v2 epoch |
| Native v2 | Yes, after validation | Byte-for-byte v2 including private offers | Fresh v2 epoch |
| Unknown, mixed or retired formats | Refuse | Refuse | Refuse |

Close the owner and all clients. Keep the original and a verified
[backup](../beta.md#close-back-up-and-troubleshoot). Use
`campaign restore Backup.campaign Restored.campaign` and open the new
package explicitly. The [restore path](../../pkg/lifecycle/package_ops.blood)
validates a complete private clone with any database sidecars. It rebuilds
the database from the saved rows, retains the campaign ID, recorded
restrictions, immutable assets and exact original row versions, and sets
the new baseline and Activity cutoff to the saved head. It validates the
closed result again before installation. The original stays unchanged.
Further edits in one copy do not reach the other.

**A new epoch ends the old session.** Pending offers, decisions, operation
receipts, grants, reviews, old Activity and presentation state do not
carry over. Recheck permissions before resuming work. Do not retry an
old operation against the restored package.

### Future native editing data

[Alpha-capable sources](source-art.md), [saved layers and tiles](model.md#saved-map-artwork) and [durable offers](record-proposals.md#save-once)
use the v2 format and schema. Test wrong versions, unknown tables, broken offer and receipt links,
invalid trees and damaged tile inventories on closed synthetic copies.
Require refusal or quarantine without silently dropping unknown data.
Keep original P6 bytes and hashes. A flattened image stays opaque. Never guess which white pixels were transparent. Only explicit reimport from a surviving source can restore alpha.
The native v1 copy procedure gives no compatibility credit to other dialects.

On ordinary reopen validate saved copy identities, order, lock and visibility,
tile and source hashes and pending offers. Recheck grants separately.
On restore or any future admitted upgrade, keep independent artwork and
its restrictions. Explain the [new epoch](record-proposals.md#reconnect-and-recover)
before selection. Never import pending authority, old reviews or display state.

## Copy, validate, select

**Proposed.** Upgrade into a new sibling package. Keep the original and an independently verified backup.

1. Require exclusive offline access to the source independently of the new format’s lock. If exclusivity cannot be proven for a legacy package, stop. Inventory and hash the entire closed package including sidecars. Copy to independent backup storage, compare byte inventories and reopen a disposable clone for recovery checks. A live database-file copy can omit committed changes, as illustrated by [SQLite WAL persistence](https://github.com/sqlite/sqlite/blob/master/src/wal.c). Prove bsqlite recovery separately under [T](gates.md).
2. Work on another copy. Recover there, apply ordered version steps with explicit field and ID maps and transaction markers. Preserve linked records and media by digest. Map [membership classifications](model.md) per dialect. Report contradictions, ambiguous labels, missing assets or unsupported fields for resolution. Never infer public permission. Quarantine legacy presentation checkpoints as private, never launch puzzles.
3. Validate counts by type, edge sets, note text, map alignment, fog, encounter state and media hashes against the source inventory. Start a fresh epoch and journal baseline. Old receipts, subscriptions, Activity and reversal stacks are invalid in the new epoch. Close, flush, reopen and compare again. On mismatch, interruption or insufficient space leave the source selected. Discard incomplete staging only after explicit cleanup.
4. Install at an unused sibling name by same-volume atomic rename without replacement and directory flush, then let the GM select the validated result. Roll back by reopening the untouched source with its compatible reader. Restore backups to a fresh destination and epoch as well. Warn that later edits remain in the other copy.

In-place schema changes save disk but cannot atomically cover external media and the manifest with a SQL rollback. Require space for copies and block if unavailable.

## Maps with flat artwork

For [layers](map-layers.md) and [terrain](terrain.md), retain the original,
private underlay and alignment. Existing flat maps need no inferred tree or
changes to the image to reopen. Add independent artwork above it explicitly.

For the proposed [editable model](model.md#proposed-editable-map-records), preserve an admitted flat map as a private underlay with its digest, calibration, pins, tokens and fog aligned. The GM can [add structure gradually](map-assets.md#start-with-a-flat-map). No automatic segmentation or interpretation of painted openings. For structured copies compare part IDs, asset versions, endpoint links, passage, overrides and patches on reopen. Missing required pieces fail validation. No working drafts or output approvals migrate.

## Representative campaign review

- **J1.5** Deferred check requiring separate GM authorization. First agree with the GM on a supported format, representative workflows and expected record, link and media inventory. Require an independently verified backup. Use an isolated disposable copy. Verify the original inventory remains unchanged, the admitted data matches the agreed inventory and the GM can reopen and save a session offline with player output still blank. Stop on unexplained loss or visibility changes. Retain a private comparison and GM assessment separately from projector evidence.

Next → [Open ownership](owner.md) · [J1 acceptance](journeys.md#j1-save-and-reopen)
