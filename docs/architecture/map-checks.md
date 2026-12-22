# Can one gesture leave half an edit?

[Map edits](map-edits.md) · **Proposed, blocked.** Compare the full state with an independent cell and position oracle. No preview, retry, rejection, Undo or Redo may publish. Record requests, receipts, revisions, versions, journal, Activity, stack entries and cursor on fresh disposable fixtures.

Use [differential tests](verification.md#properties-and-models) for generated strokes against the cell oracle. Repeat the real gestures and persistence trials below.

## Owner commands

After B/T run the real owner, regular CLI and a second subscriber on Linux and macOS. Keep the owner alive across clients. Start with room in all [history budgets](history.md).

- **J1-M.1** Move one token, then reveal the [right half](../research/fog-payloads.md#reproduce-the-size-comparison) in one stroke. For each require one command, durable revision, receipt, complete change group, Activity row and reversible entry. Verify the destination and all cells, including untouched ones. Drop a reply after commit. Reconcile and retry the same key with a fresh request ID. Require the same receipt and no second effect. Reject a changed endpoint or span under that key.
- **J1-M.2** Commit an unrelated note after the gesture. Target the gesture for Undo, then Redo. Require exact old then new values, two fresh revisions and unchanged note. Before each reversal in separate trials change a guarded dependency (same token for a move, any cell on the same fog layer for a stroke, or geometry for either). Require refusal with no extra revision or partial inverse. Repeat after [session expiry](journeys.md#j1-history-controls).
- **J1-M.3** Try stale guards, wrong map, unchanged or off-map token, empty, inverted, overlapping, repeated, unchanged or unsorted spans and excessive area. Test wire and item caps at and just above capacity. Separately keep the request small and set the reversal budget to the measured inverse size, then one byte below. A valid boundary case commits once. Every rejection and a [precommit rollback](debug.md#one-named-fault) leave state, cursor and history intact with no receipt. Interrupt a multipart change pull and require [atomic recovery](service-checks.md#contract-and-delivery).
- **J1-M.4** Drop the reply after a committed Undo. Reconnect to the same owner and reconcile the Undo key. Force an exact retry under a fresh RPC ID and that same key. Require the original receipt, one inverse revision, one change group and a single transfer between stacks. Repeat for Redo with its own key. Compare both stacks and the resulting cells or token with a no-loss run.

## GM gestures

For a small oracle use a 4 × 4 raster, zero-based `(row, column)`, one-cell brush and center samples. Visit `(1,0) → (1,1) → (1,2) → (2,2) → (1,2)`. Only `(1,0)` already has the target value. In separate reveal and conceal trials require exactly `[[1,1,3],[2,2,3]]`. Keep the token endpoints at cell centers. Record geometry, zoom and snap settings.

- **J2-M.1** After B/T/R drag through 120 samples, then brush the test path. Before release require GM-only feedback, zero gesture traffic to the owner and unchanged committed state. Release once and verify one request per changed gesture and the same outcomes as J1-M.1. Repeat with Escape, lost capture, disconnection before release, off-map release, return to origin or a wholly unchanged stroke. Require no submission even after reconnect. For loss after submission use J1-M.1. Race a remote target or geometry edit and require no stale overwrite.
  Separately save an unrelated note or stage the map while a preview is visible. Inspect the committed map, Activity and private Next. No preview position or uncommitted cell may enter any of them. Require zero player deliveries.
- **J2-M.2** With dirty notes beside Map and acknowledged Live, apply those two spans through the regular CLI. Require both fog rows to change together on the GM map. Reuse the unchanged artwork and preserve [editor and camera](sync.md#protect-the-draft). Require identical player pixels and zero deliveries. Duplicate the hint. In separate trials interrupt transfer before the group completes or supply a mismatched base. Require no partial frame or cursor advance. Recover via [watch](sync.md#subscribe-without-a-gap) and compare every cell and version to a fresh read at the same head.
- **J2-M.3** Before selecting brush and snap defaults, fix expected results by hand for a token near a snap boundary and a multi-cell brush touching the raster edge. Record the candidate edge and tie rules, origin, scale, transform and samples. Repeat the same map path at two zoom levels and with the same samples delivered together. Compare the ghost, destination and maximal changed spans to the fixture. Check every cell after commit, Undo and Redo.

Check the [open Map and notes](journeys.md#j2-live-comparisons) separately. Repeat with running and paused [physical output](display.md#live-map-checks) before claiming player safety.

## Workload budget

- **J3-M.1** After B/T/R time the [reveal, both reconnects and idle](../research/live-map-benchmark.md) on the target Mac. Preserve per-phase bytes, latency, CPU/GPU activity, wakeups, redraws, failures and missing counters. Compare identical work with the proposed budgets. During stable idle, private GM edits and safe exposure of the retained player surface require zero app redraws, presents, frame builds or frame sends for unchanged Live. Account for all safety traffic and wakeups separately. Count OS compositing separately. Repeat [J3 step 4](journeys.md#j3-reveal-a-clue) in the same valid generation. For freshly approved identical pixels, require one delivery and matching acknowledgement per running Publish or paused Resume, with zero app draws or presents. Confirm a changed reveal and safety stop still work. Qualify physical output under D and metered energy separately.

Next → [Building and road checks](map-authoring-checks.md) · [Display recovery](journeys.md#j3-reveal-a-clue) · [Benchmarks](../research/live-map-benchmark.md) · [Matrix](matrix.md#live-maps)
