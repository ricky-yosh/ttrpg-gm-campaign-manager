# Which requirements have evidence?

[Architecture](README.md) · **Acceptance criteria and prerequisites.** See [progress](../../PROGRESS/README.md) for implementation and run records. The [product brief](../../README.md) and [delivery order](milestones.md) record accepted direction. Mechanisms such as [watch recovery](sync.md#subscribe-without-a-gap) and [package upgrades](migration.md) remain proposed. Each row inherits its milestone prerequisites. Execution highlights blockers. The [PR comparison](projections.md#what-the-counts-cover) covers a subset.

[Live maps](#live-maps) · [Map authoring](#map-authoring) · [Debug and diagnostics](#debug-and-diagnostics) · [Verification progress](#verification-progress) · [Open choices](#open-choices) · [Evidence rules](#evidence-rules)

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Blood launch, IPC and cancellation | [Owner](owner.md) | [B on both targets](gates.md) | Blocked on owner and client trials on Linux and macOS. Starter passed on [Linux](../research/blood-linux.md) and [macOS](../research/blood-macos.md) |
| Native bsqlite storage and durability | [Save](save.md) | [T including flush faults and power loss](gates.md) | Blocked B and bsqlite qualification on both targets |
| Native Blood UI windows and callback lifetime | [GM and player surfaces](presenter.md) | [R on a Mac](gates.md) | Blocked B and native desktop integration |
| One writer, stable lock and endpoint identity, shutdown and standalone CLI reopen | [Owner](owner.md) · [Session lifetime](save.md#commit-protocol) | [J1-S.1, J1-S.2](storage-checks.md#one-owner) | Blocked B/T and regular CLI |
| Linked prep, membership-only roster, map and atomic encounter edits | [Model](model.md) · [Save](save.md) | [J1.1](journeys.md#j1-save-and-reopen) · [J1-S.3, J1-S.4](storage-checks.md#guarded-records) | Blocked B/T |
| Durable reopen with Activity and empty stacks, media faults | [Save](save.md) · [History](history.md) | [J1.2, J1.3](journeys.md#j1-save-and-reopen) | Blocked B/T |
| Copy upgrade and rollback by admitted format | [Migration](migration.md) | [J1.4](journeys.md#j1-save-and-reopen) | Blocked B/T and a qualified source reader |
| Representative campaign review | [Scope](../../README.md#historical-builds-and-references) | [J1.5](migration.md#representative-campaign-review) | Blocked B/T/R, supported format and GM authorization |
| Exclusive creation, safe admission, quarantine, restore and asset lifetime | [Admission](migration.md#format-and-compatibility) · [Recovery](save.md#failure-semantics) · [Retention](history.md#old-map-images) | [J1-S.5, J1-S.6, J1-S.7](storage-checks.md#recovery-and-media) | Blocked B/T, staged media also needs Presenter |
| Session-only guarded Undo and Redo | [Commit protocol](save.md#commit-protocol) | [J1-H.1](journeys.md#j1-history-controls) | Blocked B/T |
| Settings only → Clear Activity and Clear Undo/Redo | [History](history.md#settings--campaign--history) · [Catalog](rpc.md#catalog-boundaries) | [J1-H.2, J1-H.3](journeys.md#j1-history-controls) · [J2-S.1](service-checks.md#contract-and-delivery) | Blocked B/T and test GM. Denial needs regular CLI and Settings UI needs R and ordered sink |
| Activity, reversal and journal limits, asset release and receipt retries | [Budgets](history.md#one-journal-different-lifetimes) · [Assets](history.md#old-map-images) · [Receipts](save.md) | [J1-H.4, J1-H.5](journeys.md#j1-history-controls) | Blocked B/T |
| JSON-RPC by default, guarded retries and bounded transfer and continuation failure | [Wire](rpc.md#wire-contract) · [Watch](sync.md#subscribe-without-a-gap) | [J2-S.1, J2-S.2, J2-S.3](service-checks.md#contract-and-delivery) | Blocked B/T, regular CLI and test GM |
| Scoped access and actor declarations | [Catalog](rpc.md#catalog-boundaries) · [Attribution](sync.md#committed-changes) | [J2-S.4](service-checks.md#scope-and-visibility) | Blocked B/T and caller binding for scoped access |
| Missed clears leave catch-up intact | [Cutoff propagation](sync.md#committed-changes) | [J2-S.5](service-checks.md#scope-and-visibility) | Blocked B/T, regular CLI and test GM |
| Trusted attach, control loss, reattach and draft close | [Channel](rpc.md#trusted-gm-calls) · [Owner](owner.md) · [Drafts](save.md#failure-semantics) | [J2.5](journeys.md#j2-observe-an-agent) | Blocked B/T/R and ordered sink |
| CLI commit updates the private GM view without stealing focus | [RPC](rpc.md) · [Typed feed](sync.md#committed-changes) | [J2.1](journeys.md#j2-observe-an-agent) | Blocked B/T/R and ordered sink |
| Private reconnect, ambiguous replies and draft conflicts | [Watch](sync.md#subscribe-without-a-gap) · [Drafts](sync.md#protect-the-draft) | [J2.2, J2.3, J2.4](journeys.md#j2-observe-an-agent) · [J2-L.6](journeys.md#j2-live-comparisons) | Blocked B/T/R and ordered sink |
| Visible emphasis and quiet offscreen command-bar cue | [Follow](follow.md#one-rule-for-every-target) | [J2-L.1, J2-L.2](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Timing, cue controls, bursts, reduced motion and pending edits | [Controls](follow.md#follow-controls) · [Commit filter](sync.md#committed-changes) | [J2-L.3, J2-L.4, J2-L.5](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Top command search, keyboard access and pinned live rows | [Agent Activity](follow.md#open-and-pin-activity) | [J2-L.9](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Canonical Map replay and geometry fallback | [Replay](follow.md#agent-activity-and-map-replay) · [Retention](history.md) | [J2-L.8](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Private comparisons and optional pop-out routing | [GM boundary](follow.md#gm-only) · [Inspector](follow.md#agent-activity-and-map-replay) · [Presenter](presenter.md) | [J2-L.7, J2-L.10](journeys.md#j2-live-comparisons) · [Mac](display.md) | Blocked B/T/R, lab trace and distribution build on a Mac and projector for D |
| Authorized transaction expansion and hidden metadata | [Retention](history.md#historical-access) · [Filtering](audit.md#filter-before-paging) | [J2-A.1, J2-A.2](journeys.md#j2-history-privacy) | Blocked B/T, regular CLI, historical access checks and caller binding |
| Historical access after reopen, bounded pages and token failures | [Discovery](rpc.md#history-discovery) · [History query](audit.md) · [Local trust](owner.md) | [J2-A.3, J2-A.4, J2-A.5](journeys.md#j2-history-privacy) | Blocked B/T, regular CLI, historical access checks, caller binding and test GM for clears |
| GM-only approval and frozen Pause. Keep Live on data disconnect. After output loss stay blank until fresh Start and Publish | [Presenter](presenter.md) · [Owner](owner.md#lifetime-and-authority) · [Reconnect](presenter.md#idle-and-reconnect) | [J3](journeys.md#j3-reveal-a-clue) | Blocked B/T and an ordered test sink |
| Blood process driver qualification and leak replay (E) | [Test channels](presenter-checks.md#test-channels) | [J3-T.1](presenter-checks.md#qualification-and-replay) | Blocked B/T and a pinned harness |
| Generated Presenter privacy runs | [Model](presenter-checks.md#actions-and-oracle) | [J3-T.2](presenter-checks.md#qualification-and-replay) | Blocked B/T/E |
| Physical audience output and routing (D) | [Independent blanking](presenter.md#independent-blanking) · [Loss timing](display.md#loss-and-timing) | [J3-D.1, J3-D.2, J3-D.3](display.md#physical-checks) | Blocked B/T/R, distribution build and projector |
| Puzzle confinement and cleanup (H) | [Puzzle boundary](puzzles.md) | [J3-P.1](puzzles.md#puzzle-checks) | Blocked B and a Mac helper |
| GM-operated TypeScript puzzle, still lifetime and separate result edit | [Private play](puzzles.md#private-play) · [Presenter](presenter.md) | [J3-P.2](puzzles.md#puzzle-checks) | Blocked B/T/R/H/D |

## Live maps

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| One guarded token move or fog row batch with complete Undo and retry-safe Redo | [Commit and reverse](map-edits.md#commit-and-reverse) | [J1-M.1, J1-M.2, J1-M.3, J1-M.4](map-checks.md#owner-commands) | Blocked B/T, test build for rollback |
| Private preview, cancel and one undoable release | [Map gestures](map-edits.md#preview-and-release) · [Save](save.md) | [J2-M.1](map-checks.md#gm-gestures) | Blocked B/T/R and ordered sink |
| Atomic CLI fog update, missing parts and wrong base | [Map deltas](map-edits.md#commit-and-reverse) · [Catch-up](sync.md#subscribe-without-a-gap) | [J2-M.2](map-checks.md#gm-gestures) | Blocked B/T/R and ordered sink |
| Brush footprints and token snapping across zoom and edge cases | [Sampling](map-edits.md#preview-and-release) | [J2-M.3](map-checks.md#gm-gestures) | Blocked B/T/R and candidate settings |
| CLI pin move during typing, live and after data reconnect | [Open Map](map-edits.md#apply-a-remote-pin-move) · [Drafts](sync.md#protect-the-draft) | [J2-L.2](journeys.md#j2-live-comparisons) · [J2.2](journeys.md#j2-observe-an-agent) | Blocked B/T/R and ordered sink |
| Approved reveal, blank reconnect and unchanged display without app redraws | [Player surface](presenter.md#idle-and-reconnect) | [J3-D.4, J3-D.5, J3-D.6](display.md#live-map-checks) | Blocked B/T/R, distribution build and projector for D |
| Live session traffic, responsiveness and zero static player redraws | [Trial budgets](../research/live-map-benchmark.md#decision-rule) | [J3-M.1](map-checks.md#workload-budget) | Blocked B/T/R and Mac lab. Physical output needs D. Energy pending qualified metering |

## Map authoring

[Planned workflow](map-authoring.md) · [Proposed design](map-decision.md) · [Milestones](milestones.md#map-authoring). Run these cases separately from live token and fog checks.

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Reusable buildings, linked doors and flat-map cleanup | [Parts and sites](map-assets.md) · [Storage](model.md#proposed-editable-map-records) | [J1-M.5, J1-M.6](map-authoring-checks.md#parts-and-roads) | Blocked B/T and test GM |
| Sampled roads, protected details, keep-clear and passage | [Roads](map-roads.md) | [J1-M.7](map-authoring-checks.md#parts-and-roads) | Blocked B/T and test GM |
| Recheck users at Apply and reverse one complete group | [Review](map-apply.md) · [History](history.md#structural-map-edits) | [J1-M.8, J1-M.9](map-authoring-checks.md#apply-and-reverse) | Blocked B/T and test GM, rollback needs Debug |
| Scoped site, local search, adaptation and GM handoff | [Tools](map-tools.md) · [Authority](rpc.md#proposed-map-tools) · [Handoff](map-apply.md#hand-off-a-proposal) | [J2-M.4, J2-M.6](map-authoring-checks.md#tools-and-the-open-window) | Blocked B/T, regular CLI, test GM and scoped access |
| In-place review and private catch-up while typing | [Map tab](map-authoring.md) · [Sync](sync.md#proposed-map-updates) | [J2-M.5](map-authoring-checks.md#tools-and-the-open-window) | Blocked B/T/R and ordered sink |
| Hidden routes cannot shape public artwork or previews | [Public composition](presenter.md#editable-maps) | [J3-M.2](map-authoring-checks.md#player-artwork) · [J3-T.3](presenter-checks.md#qualification-and-replay) · [J3-D.7](display.md#live-map-checks) | Blocked B/T and ordered sink, generated runs need E, physical output needs R and D |

## Debug and diagnostics

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Dev-only Debug CLI before GUI, isolated setup through normal APIs | [Debug](debug.md#disposable-setup) | [J1-S.8](diagnostic-checks.md#disposable-setup) | Blocked B/T and a test build |
| Distribution excludes Debug, verification tools and test fixtures and rejects direct requests. Test arms expire on restart | [Build boundary](debug.md#one-named-fault) · [CLI](rpc.md#local-cli-boundaries) | [J2-S.6](diagnostic-checks.md#release-boundary) | Blocked B/T and paired development and distribution builds |
| Confirmed save failure, private output and restart evidence | [Fault](debug.md#one-named-fault) · [Presenter](presenter.md#serialized-transitions) · [Report](diagnostics.md) | [J1-S.9](diagnostic-checks.md#save-and-restart) · [Generated fault](presenter-checks.md#using-debug-for-setup) | Blocked B/T, test build and ordered sink. Generated replay also needs E |
| Regular CLI preview before GUI, bounded private logs and safe errors | [Error identity](rpc.md#error-identity) · [Diagnostics](diagnostics.md) | [J2-S.7, J2-S.8](diagnostic-checks.md#offline-report) | Blocked B/T and a distribution build |
| Later Copy Diagnostics preview, explicit copy, cancellation and display privacy | [GM window](diagnostics.md#later-gm-window) · [Presenter](presenter.md) | [J2-S.9](diagnostic-checks.md#copy-in-the-gm-window) | Blocked B/T/R/D and a distribution build |

## Verification progress

The [Blood plan](verification.md) is selected. Record each result by target
and contract. Toolchain checks alone earn no app credit.

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Released runner and library | [Pinned sources](../research/blood-verification.md) | [Suite and failure replay](../research/blood-verification.md#reproduce-the-release-checks) · [Child process](../research/blood-process.md) | Verified for these probes on macOS arm64. Linux pending |
| Input properties and differential checks | [RPC](rpc.md) · [Map edits](map-edits.md) | [Independent oracles](verification.md#properties-and-models) | Proposed. Needs parsers and edit logic |
| Presenter state space and implementation conformance | [Presenter](presenter.md) | [Model and observed replies](verification.md#properties-and-models) | Model proposed. Conformance blocked on a resettable implementation |
| Schedule exploration and recorded histories | [Owner](owner.md) · [Promotion](presenter.md#serialized-transitions) | [Schedule and serial order checks](verification.md#concurrency) | Models proposed. Actual histories require running clients and owner |

## Open choices

- **Map authoring.** [First workflow, delegation and external art](map-decision.md#decisions-for-the-gm) need GM direction. No model or interchange format is approved.
- **Product defaults.** [Follow activation](follow.md#follow-controls) and [local failure recording](diagnostics.md#bound-the-local-log) remain open. Select [legacy formats](migration.md#format-and-compatibility) before promising import support.
- **Candidates.** [Dense fog masks](../research/fog-payloads.md#adoption-test), [other wire formats](../research/codec-wire.md), [puzzle helpers](puzzles.md#candidate-runtime) and [workspace layouts and Zoom](../research/workspace.md) have no adoption or runtime credit. Keep JSON-RPC and changed row spans as defaults.
- **Trials.** Qualify [framing](rpc.md#wire-contract), [display lease timing](display.md#loss-and-timing), [brush and snap settings](map-checks.md#gm-gestures), [retention limits](history.md#one-journal-different-lifetimes) and [performance budgets](../research/live-map-benchmark.md#decision-rule) before fixing their values.
- **Deferred.** The [Copy button](diagnostics.md#later-gm-window) follows CLI export. [Representative campaign review](migration.md#representative-campaign-review) needs separate authorization. Keep [caller isolation](audit.md#filter-before-paging) unclaimed until a binding is demonstrated.

## Evidence rules

Keep E, generated paths, the Mill Lane variant and Debug fault replay as distinct results. Apply the [verdict and replay rules](verification.md#what-counts) to each affected change.

Record each linked ID separately. For J3, keep one procedure ID and record the result of each step by number and specification revision. Require every listed check, including negative paths. Retain IDs when reordering. Keep deterministic delivery, generated replay and physical display evidence separate. All three are needed for a player privacy claim. Record unavailable options as unsupported. A skipped case supplies no passing evidence.

**Accepted** describes chosen behavior or delivery order. **Proposed** describes a design or test awaiting qualification. A **candidate** is an alternative under study. **Deferred** means outside the current phase. **Blocked** names a missing prerequisite such as a [stack or hardware gate](gates.md). **Implemented** requires a linked code revision and runnable build. **Verified** requires a passing record for the exact build and target with fixture, commands, tool versions, expected and observed results and retained artifacts. A changed build or contract needs fresh evidence for affected cases. Link failures and reopen affected decisions. Do not promote a row from an upstream claim, a legacy run, a plan or a documentation check.

**No Campaign GM runtime gate is verified.** The released runner results cover toolchain probes only. Markdown validators, PR reports and [Linux byte proxies](../research/fog-payloads.md) give no evidence of battery savings, physical routing or audience pixels.

Next → [Acceptance journeys](journeys.md) · [Qualification gates](gates.md)
