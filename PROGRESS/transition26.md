# What survived a compiler change and a fresh restore?

[Progress](README.md) · [Blood 0.0.26](blood26.md) · [Session history](../docs/architecture/history.md) · [Restore](../docs/architecture/migration.md)

**The owner reopened the synthetic package without conversion.** Session
Undo expired. Activity, receipts and artwork stayed intact. The run covers
one native v2 fixture. Other formats and real data were outside scope.

## Two releases, one disposable campaign

On Debian 13 x86-64-v3, use the [0.0.25 writer](inspect29.md#what-passed-together)
63790566 (release manifest SHA-256 starts `c795372b`) and 0.0.26
`bfd6a80b` build 59941599 (`42d1b1d8`). The ordinary CLI and owner
binaries matched each manifest. Use fresh private state for each run.

1. Under the old owner, create an NPC with multiline Unicode notes.
   Import a three-pixel transparent PNG and an opaque P6, reference each
   from a map and rename the NPC. Retry each edit and close at revision 4.
2. Under the new owner compare head, epoch, all rows and versions, Activity
   and four receipts. Retry all four without advancing. Check stored bytes
   and export both images. P6 matched byte for byte (`9b1cde01`). The PNG
   reimported with the same canonical RGBA digest (`16cbe301`), including
   zero RGB under transparent pixels.
3. Require `history.expired` for the earlier Undo and no receipt or
   changes. In one new [ordinary stdio connection](../cmd/campaign/README.md),
   submit a prepared edit, Undo and Redo. Retry each. Verify exact row
   bodies, stack keys and receipts at revisions 5, 6 and 7.
4. Reap the owners. Back up offline, reopen and check empty stacks,
   all seven receipts, Activity and media. Restore into an unused name.
   The new epoch kept head 7, versions, rows and artwork. Its Activity
   cutoff was 7, with no groups or prior receipts. The old edit was
   rejected. The original snapshot and receipts remained unchanged.

## Evidence boundary

All four phases passed. See `dev-evidence/dec29/checks/transition26d.py`,
`blood26/synthetic2-*.log` and `blood26/synthetic2/` under that date.
The initial `synthetic1-read.log` records a probe error. It expected the
first session’s Undo to survive. The corrected run above checks the
opposite and tests a new Undo before disconnecting. Offers, grants,
reviews and player output need [separate checks](../docs/architecture/journeys.md).
