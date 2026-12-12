# How does an open GM window stay current?

[Architecture](README.md) · **Proposed.** Push ordered revision hints and pull committed changes. Keep the editor buffer separate from the synchronized cache.

## Subscribe without a gap

- The owner processes `state.watch(after)` at one queue barrier. Register the subscriber, capture head H and return the contiguous journal suffix through H, or an explicit `resyncRequired` with a consistent snapshot at H for a missing, future, expired or wrong-epoch cursor. Install a different epoch only after confirming the restored campaign and isolating old drafts. Use a snapshot for first attach. Buffer later hints until the baseline is installed. Fence responses by connection generation and package identity.
- Apply ordered after-images and tombstones as complete transactions. Advance the cursor only with the cache. Ignore duplicates. For hint 21 at cursor 20, pull `changesSince(20)` through the returned head. Pull on any gap too. Use the same resync rule on retention loss. A full subscriber queue forces disconnect and catch-up, never silent loss.
- Check head every five seconds while connected and on focus so even a missing final hint is detected. On transport loss show stale status, retain drafts and suspend submission. Reattach through watch, reconcile pending keys via receipts, then enable writes. A new owner nonce requires a new subscription. A changed campaign or epoch isolates old drafts for manual recovery and forbids old submissions.

The [old pull journal](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/crates/campaign-core/src/campaign/state_events.rs) illustrates bounded history. Push reduces idle polling latency. Unlike [SQLite data_version](https://github.com/sqlite/sqlite/blob/master/src/pragma.c), a durable application revision identifies a semantic commit and supports replay. Database file watching cannot say which edit landed.

## What the GM sees

At 20 the GM types in session S. CLI operation k9 changes NPC n7. At 21 refresh its name and linked summaries in place. A private activity entry offers **Show change** with the affected record and before/after diff while retained. Open it in a separate inspection view on request. Preserve S's bytes, base version, caret, selection, scroll and route. Full resync may only offer current state, clearly flag missing history.

Track submitted text and operation key separately. On matching receipt advance the draft base to the committed version, preserving later keystrokes as dirty. Reconcile any intervening external changes against that base.

On a dirty record keep base, local text and incoming version separately, even on deletion. Mark conflict, show comparison and require explicit discard, save as new or rebase against the new version. Never auto-apply. Neither inspection nor cache replacement stages or publishes anything.

Next → [CLI contract](rpc.md) · [J2 acceptance](journeys.md#j2-observe-an-agent)
