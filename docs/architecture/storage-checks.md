# What can break save and reopen?

[Architecture](README.md) · **J1 procedures.** Use [recorded results](../../PROGRESS/log.md#native-package-and-owner) for evidence. Full B and T remain open. Use disposable packages on Linux and macOS. Keep process and lock traces, exact requests and receipts, committed revisions and before/after inventories. Compare against an independent reader or known fixture values.

For concurrent trials also capture [call histories](verification.md#concurrency) across retries and lost replies. Keep lock, receipt and reopen observations independent.

## One owner

- **J1-S.1** Start two clients concurrently, then try both launch orders using a headless GM test client and the CLI. Exercise two paths to the same directory, a symlink, a substituted endpoint and an identity change during open. Expect one writer and one command order. A second normalized path to the same verified directory without symlinks attaches or returns busy. Refuse unsafe paths and identity mismatches before use. Reject a wrong peer, package or nonce. A losing starter never removes the winner’s endpoint.
  - With an owner active, unlink its package lock or replace it at the same path. Race another starter and send an attach or edit to the old owner, including after idle. Require no second writer, no new accepted work on identity loss and safe shutdown. An in-flight edit must reconcile to one complete outcome. Verify election handles are released on normal exit and crash, including with child clients alive.
- **J1-S.2** Detach the last client during an accepted commit and race a new attachment. Require a drained queue and closed database before lock release. Repeat by killing the owner. Only a new lock winner may replace the stale endpoint. Require a new nonce and a single effect after receipt reconciliation and any necessary exact retry. Check actual GM window launch separately in the [Mac journey](journeys.md#j2-observe-an-agent).
  Separately make one small edit via a standalone CLI with no other client. Let the owner exit. Reopen offline and retry the same key. Require the committed edit, original receipt, one retained Activity row and empty [Undo and Redo stacks](history.md).

## Guarded records

- **J1-S.3** Give one faction a member, a friendly contact, an enemy and an unclassified “Captain”. Only the member belongs on the roster. Rename a linked item and remove the membership. Reopen and check stable links and an empty roster with the other ties intact. Reject duplicate membership, dangling and foreign references and an implicit cascade. Return affected references for deletion. A guarded unlink plus delete succeeds as one revision. Repeat with a concurrent new reference and require conflict.
- **J1-S.4** Submit a group changing a turn, a condition and a pin. Use a stale participant version, wrong map and stale geometry in separate attempts. Each rejection leaves all values, versions, head and Activity unchanged. Correct the group, commit once, undo and redo in one session. In separate trials close after each of those steps and verify the whole state, including the condition, on reopen.

## Recovery and media

- **J1-S.5** Try a future manifest, future schema visible only through sidecars, unsupported dialect, escaping path, symlink and mismatched identity. Reject without initializing, recovering in place or altering any package byte or directory entry. Try both unknown and current formats with a missing lock file. Neither may create one. Compare complete inventories.
  - Race explicit creators for an unused destination. Require one validated package, one baseline and no overwrite. Repeat with a pre-existing empty directory and interrupt before and after installation. Refuse an occupied name and never select partial staging. After an uncertain install inspect the destination before retrying.
  - [Fail stage setup and copying](../../tests/native/vault.blood) at the manifest, syncing the database copy, a sidecar and an asset. Repeat each failure. Require no abandoned copies after handled errors, no destination, and unchanged source and unrelated stages. An abrupt process exit or a second failure during cleanup can leave a private stage for inspection.
- **J1-S.6** On admitted packages separately corrupt the database, omit a committed receipt, introduce duplicate IDs, break a link and remove or corrupt required media. Require a quarantine diagnosis and no writable session or empty replacement. Reject a damaged backup. Restore a validated backup to a new destination and epoch. Verify the baseline, reject the old epoch’s submissions and accept one new edit. A missing replay-only image must still permit a normal open.
- **J1-S.7** In the [media trials](../../tests/media/README.md), switch a map to a new digest while a reader, a staged frame dependency or a backup holds a reference to the old asset. Run collection after clearing reversal history and after each release. Verify unchanged bytes while any required reference survives. After the last release require eligibility for collection even if an Activity digest remains. [Retention](history.md#old-map-images) determines eligibility.

## CLI artwork and backup

- **J1-S.10** [Import and attach](../../cmd/campaign/README.md#attach-artwork-to-a-new-map) a synthetic PNG, JPEG and P6 image in separate runs. Compare dimensions and digest to [canonical source bytes](source-art.md). Check the [transparent PNG](source-art.md#transparent-import-checks) separately from opaque JPEG and unchanged P6. Compare each permitted export with its declared format. Record the current white conversion as a beta regression control only. Refuse unsupported input and occupied export paths without replacing files. Close clients and [back up and restore](../beta.md#close-back-up-and-troubleshoot) to fresh destinations. Compare the attached bytes and map data after reopen. Require an unchanged source, a new restore epoch and refusal of old writes. Exercise occupied destinations and failed staging as in J1-S.5.

Next → [Save and reopen](journeys.md#j1-save-and-reopen) · [Evidence matrix](matrix.md)
