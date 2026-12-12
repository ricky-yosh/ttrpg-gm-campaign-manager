# How does a package cross versions?

[Architecture](README.md) · **Proposed.** Upgrade into a new sibling package. Keep the original and an independently verified backup. Never open real campaigns during research.

## Format and compatibility

A new local `.campaign` directory contains a manifest (package format, campaign ID, database path), local Turso database with schema version, history epoch and revision, engine sidecars and immutable `assets/`. Cross-check identities. Keep wire version independent. Reject future or unknown formats without writing. Bound reads, reject escaping paths, symlinks, duplicate IDs and malformed assets.

The [older headless contract](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md) describes `campaign.sqlite`, assets, possible WAL and v1–v30 readers. These are candidate fixture families, not promised compatibility. Identify each legacy dialect explicitly. [Turso compatibility notes](https://github.com/tursodatabase/turso/blob/14c79977ff71789c188f64e253679e9991cf54b5/COMPAT.md) cannot prove a particular source opens safely. Require a qualified reader for each admitted version.

## Copy, validate, select

1. Require exclusive offline access. Inventory and hash the entire closed package including sidecars. Copy to independent backup storage, compare byte inventories and reopen a disposable clone for recovery checks. A live database-file copy can omit committed changes, as illustrated by [SQLite WAL persistence](https://github.com/sqlite/sqlite/blob/master/src/wal.c). Prove Turso behavior separately.
2. Work on another copy. Recover there, apply ordered version steps with explicit field and ID maps and transaction markers. Preserve linked records and media by digest. Rebuild rosters from affiliations and report contradictions, missing assets or unsupported fields for resolution. Never infer public permission. Quarantine legacy presentation checkpoints as private, never launch puzzles.
3. Validate counts by type, edge sets, note text, map alignment, fog, encounter state and media hashes against the source inventory. Start a fresh epoch and journal baseline. Close, flush, reopen and compare again. On mismatch, interruption or insufficient space leave the source selected. Discard incomplete staging only after explicit cleanup.
4. Publish to an unused sibling name by same-volume atomic rename and directory flush, then let the GM select the validated result. Roll back by reopening the untouched source with its compatible reader. Restore backups to a fresh destination and epoch as well. Warn that later edits remain in the other copy.

In-place schema changes save disk but cannot atomically cover external media and the manifest with a SQL rollback. Require space for copies and block if unavailable.

Next → [Open ownership](owner.md) · [J1 acceptance](journeys.md#j1-save-and-reopen)
