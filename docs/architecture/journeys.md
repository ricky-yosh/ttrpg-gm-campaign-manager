# What would falsify the design?

[Architecture](README.md) · **Proposed acceptance contracts.** Use disposable fixtures only. Each journey needs a recorded run on the named build. A single counterexample fails the corresponding decision.

## J1 Save and reopen

1. In a synthetic package prepare a session linked to a thread and NPC. Commit one group adding the NPC affiliation, a session note, map image, grid, token, fog and encounter turn. Record receipt, head and asset hash.
2. Close all clients and owner. Move the closed package, reopen offline and compare IDs, edges, exact note text, derived faction roster, grid coordinates, fog, token and turn. Expect one revision for the group and the same asset hash. Require the retained edit in Activity and its receipt on retry, with empty Undo and Redo stacks. In separate runs close with each stack populated and verify neither returns.
3. Inject failure at media write, flush, install and directory flush. Require old head and intact old assets, allowing only unreferenced leftovers. Repeat with disk full before commit, kill before commit and kill after durable commit before reply. Expect either complete old state or complete new state, never mixed. Acknowledged work must survive. For the lost reply require the original receipt and revision on lookup and exact retry, with one effect. Capture transaction outcomes, reopened snapshots and media inventories.
4. For each admitted legacy fixture repeat [copy upgrade](migration.md), interrupt before publication and try a future version. Compare original hashes, validate restored backup and show that rejected cases never replaced the source.

### J1 History controls

Use [History settings](history.md) on disposable fixtures. Record head, receipt, asset references and player digest before and after each clear. Require unchanged campaign data, retry results and output.

1. Within one session undo and redo an edit across an unrelated commit. Require two fresh revisions and preservation of the unrelated change. In fresh runs commit an overlapping edit immediately before each attempted reversal and require conflict without a further revision.
2. Disconnect a second subscriber, commit a move in the active session, pin its preview and **Clear Activity**. Require no covered entries or previews after filter changes, reconnect or reopen. Before closing, verify contiguous catch-up from the old cursor with only “Up to date” in the summary, then successful Undo. Its new revision must appear above the cutoff.
3. With both stacks populated, **Clear Undo/Redo**. Require both empty, retained Activity still replayable, and only reversal references released. A shared map must remain readable.
4. Force each count and byte limit separately using small edits and large notes. Require whole-group expiry, no partial replay, guarded refusal of expired Undo, and original receipts. Require explicit resync for a missing journal range and uninterrupted catch-up when only Activity or Undo expires. Release the last required reference to a replaced map and verify replay alone does not retain its bytes.

## J2 Observe an agent

1. Keep a real Mac GM window open at 20 with dirty session S. Run the [CLI example](rpc.md). Capture receipt 21, feed and GUI state. Require Willow and refreshed links without reload on the first completed catch-up. Show change on request and compare draft bytes and position before and after.
2. Disconnect the subscription, commit 22 and 23, reconnect with 21 while committing 24 at the watch barrier. Require exactly-once application in order through 24. Drop the last hint and require convergence on the next successful head check. Repeat with duplicates, overflow and expired history. Require explicit baseline replacement on retention loss and equality with a fresh owner query.
3. Submit a GM draft and drop its reply after commit. Type further before reconnect. Require receipt reconciliation to advance the submitted base once while retaining later text as dirty. Retry the exact request and require no duplicate revision.
4. Repeat with a dirty n7 and a remote deletion. Require conflict and preserved input. Restore to another epoch and reject old writes. Require no new published content throughout. A stopped or restarted owner must blank. Retain cursor trace, before/after editor observations and output digests.

### J2 Live comparisons

Run the [Follow rule](follow.md) on a Mac with Follow enabled. Reset the fixture between cases. Capture the accepted revision, first rendered GM frame after cache application, editor state, camera and every player delivery. Record the chosen timing and motion settings. Compare exact editor values and map transforms. Use the GM render trace and a monotonic clock to measure cue onset and expiry, independently of the headless pilot.

1. Move Mill from B3 to E5 via CLI with both cells visible. In that first frame require one B3 ghost, one emphasized E5 pin, zero edge previews and unchanged center and zoom. Hit-test B3 and query the owner. Only E5 may select or represent Mill. Repeat with the NPC rename visible and require emphasis on the name alone.
2. Repeat the move with E5 clipped, then offscreen, then while typing in S on another page. Require exactly one edge comparison showing both cells. Compare route, scroll, focus, selection, caret, draft bytes and camera against the same keystrokes without a move. Return to the map and verify unchanged framing.
3. For a trial with a two-second interval, require fade onset within one rendered frame of two seconds after the last update. Repeat holding by hover and keyboard focus beyond expiry. Pin it, pop it out and send a different offscreen edit. Require one persistent Mill comparison until Escape restores editor focus.
4. In a fresh burst move B3 → D4 → E5 before expiry. Require one B3 → E5 comparison, both committed revisions and separate Activity replays with zero writes. Repeat with deletion during the burst and require “Removed” with zero movement ghosts. Change grid version and reject any misplaced historical marker.
5. Repeat with reduced motion and require readable static differences with zero animated transitions. Disable Follow and require zero automatic comparisons and a working manual replay. Re-enable Follow. Hold a request pending, then reject it. Expect no cue or history entry.
6. With no cutoff, reconnect through H with missed edits under both Follow settings. Require no catch-up cues and exactly one dismissible Activity status with the recovered range or gap and head H. With Follow on, require one cue for the first fresh edit beyond H, even after a duplicate hint.
7. Repeat with [paused output](display.md) and while running. Capture every serialized player message and synchronized projector video through pop-out and replay. Require zero comparison metadata or private windows and identical Live pixels until explicit publication. Explicitly Publish while running or Resume with an eligible frame while paused and verify only the reviewed pixels arrive. Separately attempt a pop-out on the player display and change display routing. Require refusal or hiding, with safety blanking on uncertainty.
8. After reopening, pin Agent Activity while typing notes. Filter a recorded agent-attributed CLI move B3 → E5 from mixed edits. With Mill now at F6 and all three cells visible in the saved framing, choose **Show on Map** twice. Require one Map tab, historical B3 → E5 overlays, one selectable Mill at F6, unchanged draft on return and zero new revisions, Undo entries, staging or player deliveries. Change the map transform and repeat with the old asset still available. Require text only and zero historical markers.

### J2 History privacy

Use two disposable campaigns with the same [history query](audit.md) scope, visible starting revision 120 and no permission to see later revision numbers. Keep both within retention.

1. Start both runs with no caption. Move Mill B3 → E5, then commit caption “Ford” and an authorized location rename together. In the mixed run only, insert a hidden edit setting Mill’s caption to private SECRET-7 between the two visible commits and add a forbidden note change to the rename transaction. Permit the new caption but never its private predecessor.
2. Query Mill with limit one, with and without expansion. Both runs must yield identical permitted fields and values, actor metadata, page counts (1, 1), continuation presence (yes, no) and completion status. Compare token presence, never token bytes. Require no old caption, secret, hidden IDs, hidden counts or revision hints. Only expansion adds the location rename. Require zero writes and player deliveries.
3. Narrow access to exclude the second commit after page one. Reuse the expanded cursor and require an empty incomplete result without continuation. A fresh query returns just the move. Widen access again and reject both the original cursor and the narrower checkpoint. With stable access verify a valid checkpoint returns only later changes. Separately repeat with Clear Activity and retention expiry. Reject affected cursors without details, preserve receipt retry and check [sync behavior](history.md) independently.

## J3 Reveal a clue

1. Show approved A, Pause and record its digest. Navigate privately, stage clue B, edit an unrelated note through CLI and attempt an agent reveal. Capture every player delivery. Only A may be visible until the GM approves Resume. Then require B despite the unrelated edit.
2. Repeat from paused A with B staged. Change B's source, reject the stale Resume and keep A. Rebuild and approve B in the GM preview, Resume once and require the exact reviewed B with no intermediate leak. Confirm Next cleared. Stop and restart blank.
3. Race a dependent edit against Resume in both queue orders. Edit first must reject Resume. Promotion first must deliver the reviewed B unchanged even if the edit precedes acknowledgement.
4. Compare the [headless model](tear.md) with separate [physical evidence](display.md). A leaked field, one wrong frame or failure to reveal approved B falsifies the boundary.

Next → [Requirements and evidence](matrix.md)
