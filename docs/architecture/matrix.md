# Which requirements have evidence?

[Architecture](README.md) · **Beta snapshot at `5c34072`.** Execution links identify code and tests present at this revision. A test file supplies no passing evidence. Work on the native GM window, player display and puzzles is active outside this snapshot. See [progress](../../PROGRESS/README.md) for run records.

Each row retains its [qualification prerequisites](milestones.md). Use [focused checks](verification.md) for beta work. Deferred manual QA and extended trials limit claims without blocking feature implementation. The [PR comparison](projections.md#what-the-counts-cover) covers a subset.

[Live maps](#live-maps) · [Map authoring](#map-authoring) · [Debug and diagnostics](#debug-and-diagnostics) · [Verification progress](#verification-progress) · [Open choices](#open-choices) · [Evidence rules](#evidence-rules)

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Blood launch, IPC and cancellation | [Owner](owner.md) | [B on both targets](gates.md) | [Owner election](../../pkg/ipc/ownership.blood) and [runtime](../../pkg/runtime/owner.blood). B open on both targets |
| Native bsqlite storage and durability | [Save](save.md) | [T including flush faults and power loss](gates.md) | [Admission](../../pkg/storage/admission.blood) and [writes](../../pkg/storage/write.blood). T open |
| Native Blood UI windows and callback lifetime | [GM and player surfaces](presenter.md) | [R on a Mac](gates.md) | [Hidden-window probe](../../scripts/check-ui.py) only. Integrated R pending |
| One writer, stable lock and endpoint identity, shutdown and standalone CLI reopen | [Owner](owner.md) · [Session lifetime](save.md#commit-protocol) | [J1-S.1, J1-S.2](storage-checks.md#one-owner) | [IPC trials](../../tests/ipc/run.py) and [owner tests](../../tests/runtime/run.py) |
| Linked prep, membership-only roster, map and atomic encounter edits | [Model](model.md) · [Save](save.md) | [J1.1](journeys.md#j1-save-and-reopen) · [J1-S.3, J1-S.4](storage-checks.md#guarded-records) | [Edit handlers](../../pkg/model/edits.blood) and [CLI cases](../../tests/campaign/run.py) |
| Durable reopen with Activity and empty stacks, media faults | [Save](save.md) · [History](history.md) | [J1.2, J1.3](journeys.md#j1-save-and-reopen) | [Commit path](../../pkg/engine/commit.blood) and [interruption cases](../../tests/recovery/interruptions.py) |
| Copy upgrade and rollback by admitted format | [Migration](migration.md) | [J1.4](journeys.md#j1-save-and-reopen) | Legacy upgrade blocked on a qualified source reader per dialect |
| Representative campaign review | [Scope](../../README.md#historical-builds-and-references) | [J1.5](migration.md#representative-campaign-review) | Deferred. Requires a supported format, GM authorization and verified backup |
| Exclusive creation, safe admission, quarantine, restore and asset lifetime | [Admission](migration.md#format-and-compatibility) · [Recovery](save.md#failure-semantics) · [Retention](history.md#old-map-images) | [J1-S.5, J1-S.6, J1-S.7](storage-checks.md#recovery-and-media) | [Package operations](../../pkg/lifecycle/package_ops.blood) and [media trials](../../tests/media/trial.py) |
| Session-only guarded Undo and Redo | [Commit protocol](save.md#commit-protocol) | [J1-H.1](journeys.md#j1-history-controls) | [History engine](../../pkg/history/history.blood) and [CLI trials](../../tests/history/trial.py) |
| Settings only → Clear Activity and Clear Undo/Redo | [History](history.md#settings--campaign--history) · [Catalog](rpc.md#catalog-boundaries) | [J1-H.2, J1-H.3](journeys.md#j1-history-controls) · [J2-S.1](service-checks.md#contract-and-delivery) | [Trusted clears](../../pkg/engine/dispatch.blood). Settings UI pending |
| Activity, reversal and journal limits, asset release and receipt retries | [Budgets](history.md#one-journal-different-lifetimes) · [Assets](history.md#old-map-images) · [Receipts](save.md) | [J1-H.4, J1-H.5](journeys.md#j1-history-controls) | [Retention tests](../../pkg/engine/retention_tests.blood). Trial limits remain open |
| JSON-RPC by default, guarded retries and bounded transfer and continuation failure | [Wire](rpc.md#wire-contract) · [Watch](sync.md#subscribe-without-a-gap) | [J2-S.1, J2-S.2, J2-S.3](service-checks.md#contract-and-delivery) | [CLI](../../cmd/campaign/run.blood), [chunking](../../pkg/engine/chunks.blood) and [service cases](../../tests/service/main.py) |
| Scoped access and actor declarations | [Catalog](rpc.md#catalog-boundaries) · [Attribution](sync.md#committed-changes) | [J2-S.4](service-checks.md#scope-and-visibility) | [Session binding](../../pkg/runtime/sessions.blood) and [access policy](../../pkg/runtime/policy.blood). Isolation proof pending |
| Missed clears leave catch-up intact | [Cutoff propagation](sync.md#committed-changes) | [J2-S.5](service-checks.md#scope-and-visibility) | [Sync client](../../pkg/sync/client.blood) and [cutoff cases](../../tests/service/streams.py) |
| Trusted attach, control loss, reattach and draft close | [Channel](rpc.md#trusted-gm-calls) · [Owner](owner.md) · [Drafts](save.md#failure-semantics) | [J2.5](journeys.md#j2-observe-an-agent) | [Sessions](../../pkg/runtime/sessions.blood). Trusted GUI attach and close trials pending |
| CLI commit updates the private GM view without stealing focus | [RPC](rpc.md) · [Typed feed](sync.md#committed-changes) | [J2.1](journeys.md#j2-observe-an-agent) | [GM view contract](../../pkg/gmview/types.blood). Live focus check pending |
| Private reconnect, ambiguous replies and draft conflicts | [Watch](sync.md#subscribe-without-a-gap) · [Drafts](sync.md#protect-the-draft) | [J2.2, J2.3, J2.4](journeys.md#j2-observe-an-agent) · [J2-L.6](journeys.md#j2-live-comparisons) | [Draft handling](../../pkg/client/drafts.blood). GUI reconnect trials pending |
| Visible emphasis and quiet offscreen command-bar cue | [Follow](follow.md#one-rule-for-every-target) | [J2-L.1, J2-L.2](journeys.md#j2-live-comparisons) | [Follow logic](../../pkg/client/follow.blood). Visual checks pending |
| Timing, cue controls, bursts, reduced motion and pending edits | [Controls](follow.md#follow-controls) · [Commit filter](sync.md#committed-changes) | [J2-L.3, J2-L.4, J2-L.5](journeys.md#j2-live-comparisons) | [Follow tests](../../pkg/client/follow_tests.blood). Render timing pending |
| Top command search, keyboard access and pinned live rows | [Agent Activity](follow.md#open-and-pin-activity) | [J2-L.9](journeys.md#j2-live-comparisons) | [Activity state](../../pkg/client/activity.blood). Keyboard and layout checks pending |
| Canonical Map replay and geometry fallback | [Replay](follow.md#agent-activity-and-map-replay) · [Retention](history.md) | [J2-L.8](journeys.md#j2-live-comparisons) | [Replay logic](../../pkg/client/detail.blood). Map UI trial pending |
| Private comparisons and optional pop-out routing | [GM boundary](follow.md#gm-only) · [Inspector](follow.md#agent-activity-and-map-replay) · [Presenter](presenter.md) | [J2-L.7, J2-L.10](journeys.md#j2-live-comparisons) · [Mac](display.md) | Record whether an inspector is available. Lab trace and physical routing deferred |
| Authorized transaction expansion and hidden metadata | [Retention](history.md#historical-access) · [Filtering](audit.md#filter-before-paging) | [J2-A.1, J2-A.2](journeys.md#j2-history-privacy) | [Visibility filtering](../../pkg/audit/access.blood). Scoped comparisons pending |
| Historical access after reopen, bounded pages and token failures | [Discovery](rpc.md#history-discovery) · [History query](audit.md) · [Local trust](owner.md) | [J2-A.3, J2-A.4, J2-A.5](journeys.md#j2-history-privacy) | [Query](../../pkg/audit/query.blood) and [history cases](../../tests/audit/run.py). Caller isolation unqualified |
| GM-only approval and frozen Pause. Keep Live on data disconnect. After output loss stay blank until fresh Start and Publish | [Presenter](presenter.md) · [Owner](owner.md#lifetime-and-authority) · [Reconnect](presenter.md#idle-and-reconnect) | [J3](journeys.md#j3-reveal-a-clue) | [Presenter controls](../../pkg/presenter/owner.blood), [receiver](../../pkg/presenter/receiver.blood) and [fixed J3 cases](../../tests/reveal/run.py) |
| Blood process driver qualification and leak replay (E) | [Test channels](presenter-checks.md#test-channels) | [J3-T.1](presenter-checks.md#qualification-and-replay) | [Model adapter](../../tests/verification/adapter.blood). Real process qualification deferred |
| Generated Presenter privacy runs | [Model](presenter-checks.md#actions-and-oracle) | [J3-T.2](presenter-checks.md#qualification-and-replay) | [Model walks](../../tests/verification/walk.blood). Generated process evidence deferred until E |
| Physical audience output and routing (D) | [Independent blanking](presenter.md#independent-blanking) · [Loss timing](display.md#loss-and-timing) | [J3-D.1, J3-D.2, J3-D.3](display.md#physical-checks) | Deferred to manual Mac and projector QA |
| Puzzle confinement and cleanup (H) | [Puzzle boundary](puzzles.md) | [J3-P.1](puzzles.md#puzzle-checks) | Helper work active. Confinement and cleanup unqualified |
| GM-operated TypeScript puzzle, still lifetime and separate result edit | [Private play](puzzles.md#private-play) · [Presenter](presenter.md) | [J3-P.2](puzzles.md#puzzle-checks) | Puzzle integration active. Physical still and result checks pending H and D |

## Live maps

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| One guarded token move or fog row batch with complete Undo and retry-safe Redo | [Commit and reverse](map-edits.md#commit-and-reverse) | [J1-M.1, J1-M.2, J1-M.3, J1-M.4](map-checks.md#owner-commands) | [Map edits](../../pkg/maps/edits.blood) and [fog logic](../../pkg/maps/fog.blood) |
| Private preview, cancel and one undoable release | [Map gestures](map-edits.md#preview-and-release) · [Save](save.md) | [J2-M.1](map-checks.md#gm-gestures) | [Preview logic](../../pkg/maps/preview.blood). GUI gestures pending |
| Atomic CLI fog update, missing parts and wrong base | [Map deltas](map-edits.md#commit-and-reverse) · [Catch-up](sync.md#subscribe-without-a-gap) | [J2-M.2](map-checks.md#gm-gestures) | [Stream tests](../../pkg/engine/stream_tests.blood). Open Map trial pending |
| Brush footprints and token snapping across zoom and edge cases | [Sampling](map-edits.md#preview-and-release) | [J2-M.3](map-checks.md#gm-gestures) | [Cell oracle](../../pkg/maps/oracle_tests.blood). Zoom and snap trials pending |
| CLI pin move during typing, live and after data reconnect | [Open Map](map-edits.md#apply-a-remote-pin-move) · [Drafts](sync.md#protect-the-draft) | [J2-L.2](journeys.md#j2-live-comparisons) · [J2.2](journeys.md#j2-observe-an-agent) | [Client state](../../pkg/client/state.blood). Typing and camera checks pending |
| Approved reveal, blank reconnect and unchanged display without app redraws | [Player surface](presenter.md#idle-and-reconnect) | [J3-D.4, J3-D.5, J3-D.6](display.md#live-map-checks) | [Receiver tests](../../pkg/presenter/receiver_tests.blood). Physical D deferred |
| Live session traffic, responsiveness and zero static player redraws | [Trial budgets](../research/live-map-benchmark.md#decision-rule) | [J3-M.1](map-checks.md#workload-budget) | Extended Mac benchmarks, metering and physical checks deferred |

## Map authoring

[Planned workflow](map-authoring.md) · [Proposed design](map-decision.md) · [Milestones](milestones.md#map-authoring). Run these cases separately from live token and fog checks.

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Reusable buildings, linked doors and flat-map cleanup | [Parts and sites](map-assets.md) · [Storage](model.md#proposed-editable-map-records) | [J1-M.5, J1-M.6](map-authoring-checks.md#parts-and-roads) | [Part editing](../../pkg/structure/editing.blood) and [layout](../../pkg/structure/layout.blood) |
| Sampled roads, protected details, keep-clear and passage | [Roads](map-roads.md) | [J1-M.7](map-authoring-checks.md#parts-and-roads) | [Road fitting](../../pkg/roads/fit.blood) and [passage](../../pkg/roads/passage.blood) |
| Recheck users at Apply and reverse one complete group | [Review](map-apply.md) · [History](history.md#structural-map-edits) | [J1-M.8, J1-M.9](map-authoring-checks.md#apply-and-reverse) | [Plan guards](../../pkg/structure/guard.blood) and [Apply](../../pkg/structure/plans.blood). Rollback trial pending |
| Scoped site, local search, adaptation and GM handoff | [Tools](map-tools.md) · [Authority](rpc.md#proposed-map-tools) · [Handoff](map-apply.md#hand-off-a-proposal) | [J2-M.4, J2-M.6](map-authoring-checks.md#tools-and-the-open-window) | [Scoped search](../../pkg/structure/search.blood) and [catalog](../../pkg/catalog/structure.blood). Handoff checks pending |
| In-place review and private catch-up while typing | [Map tab](map-authoring.md) · [Sync](sync.md#proposed-map-updates) | [J2-M.5](map-authoring-checks.md#tools-and-the-open-window) | Native Map review and reconnect trial pending |
| Hidden routes cannot shape public artwork or previews | [Public composition](presenter.md#editable-maps) | [J3-M.2](map-authoring-checks.md#player-artwork) · [J3-T.3](presenter-checks.md#qualification-and-replay) · [J3-D.7](display.md#live-map-checks) | [Artwork projection](../../pkg/artwork/projection.blood) and [render tests](../../tests/render/run.py). Generated and physical trials deferred |

## Debug and diagnostics

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Dev-only Debug CLI before GUI, isolated setup through normal APIs | [Debug](debug.md#disposable-setup) | [J1-S.8](diagnostic-checks.md#disposable-setup) | [Development launcher](../../cmd/labtool/main.blood) and [lab owner](../../cmd/labowner/main.blood) |
| Distribution excludes Debug, verification tools and test fixtures and rejects direct requests. Test arms expire on restart | [Build boundary](debug.md#one-named-fault) · [CLI](rpc.md#local-cli-boundaries) | [J2-S.6](diagnostic-checks.md#release-boundary) | [Build targets](../../scripts/build.sh) separated. Distribution inspection pending |
| Confirmed save failure, private output and restart evidence | [Fault](debug.md#one-named-fault) · [Presenter](presenter.md#serialized-transitions) · [Report](diagnostics.md) | [J1-S.9](diagnostic-checks.md#save-and-restart) · [Generated fault](presenter-checks.md#using-debug-for-setup) | [Fault tests](../../tests/lab/test_debug.py). Generated replay deferred |
| Regular CLI preview before GUI, bounded private logs and safe errors | [Error identity](rpc.md#error-identity) · [Diagnostics](diagnostics.md) | [J2-S.7, J2-S.8](diagnostic-checks.md#offline-report) | [Local log](../../pkg/diagnostics/store.blood) and [offline tests](../../tests/diagnostics/test_offline.py) |
| Later Copy Diagnostics preview, explicit copy, cancellation and display privacy | [GM window](diagnostics.md#later-gm-window) · [Presenter](presenter.md) | [J2-S.9](diagnostic-checks.md#copy-in-the-gm-window) | GM Copy integration pending. Physical privacy QA deferred |

## Verification progress

The [Blood plan](verification.md) is selected. Record each result by target
and contract. Toolchain checks alone earn no app credit.

| Requirement | Owning contract | Verification contract | Execution |
| --- | --- | --- | --- |
| Released runner and library | [Pinned sources](../research/blood-verification.md) | [Suite and failure replay](../research/blood-verification.md#reproduce-the-release-checks) · [Child process](../research/blood-process.md) | Verified for these probes on macOS arm64. Linux pending |
| Input properties and differential checks | [RPC](rpc.md) · [Map edits](map-edits.md) | [Independent oracles](verification.md#properties-and-models) | [Wire tests](../../pkg/wire/rpc_tests.blood) and [fog oracle](../../pkg/maps/oracle_tests.blood) |
| Presenter state space and implementation conformance | [Presenter](presenter.md) | [Model and observed replies](verification.md#properties-and-models) | [Model](../../tests/verification/model.blood) and [conformance tests](../../tests/verification/adapter_tests.blood). Exhaustive checks deferred |
| Schedule exploration and recorded histories | [Owner](owner.md) · [Promotion](presenter.md#serialized-transitions) | [Schedule and serial order checks](verification.md#concurrency) | [Schedule tests](../../tests/verification/schedules_tests.blood). Recorded history qualification deferred |

## Open choices

- **Map authoring.** [Workflow priorities, delegation and external art](map-decision.md#decisions-for-the-gm) remain open. The beta implementation does not settle the interchange format.
- **Product defaults.** [Follow activation](follow.md#follow-controls) and [local failure recording](diagnostics.md#bound-the-local-log) remain open. Select [legacy formats](migration.md#format-and-compatibility) before promising import support.
- **Candidates.** [Dense fog masks](../research/fog-payloads.md#adoption-test), [other wire formats](../research/codec-wire.md), [puzzle helpers](puzzles.md#candidate-runtime) and [workspace layouts and Zoom](../research/workspace.md) have no adoption or runtime credit. Keep JSON-RPC and changed row spans as defaults.
- **Trials.** Qualify [framing](rpc.md#wire-contract), [display lease timing](display.md#loss-and-timing), [brush and snap settings](map-checks.md#gm-gestures), [retention limits](history.md#one-journal-different-lifetimes) and [performance budgets](../research/live-map-benchmark.md#decision-rule) before fixing their values.
- **Remaining work.** Integrate the [Copy button](diagnostics.md#later-gm-window) with CLI export. [Representative campaign review](migration.md#representative-campaign-review) needs separate authorization. Keep [caller isolation](audit.md#filter-before-paging) unclaimed until a binding is demonstrated.

## Evidence rules

Keep E, generated paths, the Mill Lane variant and Debug fault replay as distinct results. Apply the [verdict and replay rules](verification.md#what-counts) before claiming qualification.

Record each linked ID separately. For J3, keep one procedure ID and record the result of each step by number and specification revision. Require every listed check, including negative paths. Retain IDs when reordering. Keep deterministic delivery, generated replay and physical display evidence separate. All three are needed for a player privacy claim. Record unavailable options as unsupported. A skipped case supplies no passing evidence.

**Accepted** describes chosen behavior or delivery order. **Proposed** describes a design or test awaiting qualification. A **candidate** is an alternative under study. **Deferred** means outside the current phase. **Blocked** names a missing prerequisite such as a [stack or hardware gate](gates.md). **Implemented** requires a linked code revision and runnable build. **Verified** requires a passing record for the exact build and target with fixture, commands, tool versions, expected and observed results and retained artifacts. A changed build or contract needs fresh evidence for affected cases. Link failures and reopen affected decisions. Do not promote a row from an upstream claim, a legacy run, a plan or a documentation check.

**No Campaign GM runtime gate is verified.** The released runner results cover toolchain probes only. Markdown validators, PR reports and [Linux byte proxies](../research/fog-payloads.md) give no evidence of battery savings, physical routing or audience pixels.

Next → [Acceptance journeys](journeys.md) · [Qualification gates](gates.md)
