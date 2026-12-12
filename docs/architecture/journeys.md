# What would falsify the design?

[Architecture](README.md) · **Proposed acceptance contracts.** Use disposable fixtures only. Each journey needs a recorded run on the named build. A single counterexample fails the corresponding decision.

## J1 Save and reopen

1. In a synthetic package prepare a session linked to a thread and NPC. Commit one group adding the NPC affiliation, a session note, map image, grid, token, fog and encounter turn. Record receipt, head and asset hash.
2. Close all clients and owner. Move the closed package, reopen offline and compare IDs, edges, exact note text, derived faction roster, grid coordinates, fog, token and turn. Expect one revision for the group and the same asset hash. Undo and redo the latest group after reopen. Separately add 100 commits and require the expired original to refuse undo while its receipt still resolves. In a fresh run verify undo creates a new revision and refuses an overlapping edit without changing head.
3. Inject failure at media write, flush, install and directory flush. Require old head and intact old assets, allowing only unreferenced leftovers. Repeat with disk full before commit, kill before commit and kill after durable commit before reply. Expect either complete old state or complete new state, never mixed. Acknowledged work must survive. For the lost reply require the original receipt and revision on lookup and exact retry, with one effect. Capture transaction outcomes, reopened snapshots and media inventories.
4. For each admitted legacy fixture repeat [copy upgrade](migration.md), interrupt before publication and try a future version. Compare original hashes, validate restored backup and show that rejected cases never replaced the source.

## J2 Observe an agent

1. Keep a real Mac GM window open at 20 with dirty session S. Run the [CLI example](rpc.md). Capture receipt 21, feed and GUI state. Require Willow and refreshed links without reload on the first completed catch-up. Show change on request and compare draft bytes and position before and after.
2. Disconnect the subscription, commit 22 and 23, reconnect with 21 while committing 24 at the watch barrier. Require exactly-once application in order through 24. Drop the last hint and require convergence on the next successful head check. Repeat with duplicates, overflow and expired history. Require explicit baseline replacement on retention loss and equality with a fresh owner query.
3. Submit a GM draft and drop its reply after commit. Type further before reconnect. Require receipt reconciliation to advance the submitted base once while retaining later text as dirty. Retry the exact request and require no duplicate revision.
4. Repeat with a dirty n7 and a remote deletion. Require conflict and preserved input. Restore to another epoch and reject old writes. Require no new published content throughout. A stopped or restarted owner must blank. Retain cursor trace, before/after editor observations and output digests.

## J3 Reveal a clue

1. Show approved A, Pause and record its digest. Navigate privately, stage clue B, edit an unrelated note through CLI and attempt an agent reveal. Capture every player delivery. Only A may be visible until the GM approves Resume. Then require B despite the unrelated edit.
2. Repeat from paused A with B staged. Change B's source, reject the stale Resume and keep A. Rebuild and approve B in the GM preview, Resume once and require the exact reviewed B with no intermediate leak. Confirm Next cleared. Stop and restart blank.
3. Race a dependent edit against Resume in both queue orders. Edit first must reject Resume. Promotion first must deliver the reviewed B unchanged even if the edit precedes acknowledgement.
4. Compare the [headless model](tear.md) with separate [physical evidence](display.md). A leaked field, one wrong frame or failure to reveal approved B falsifies the boundary.

Next → [Requirements and evidence](matrix.md)
