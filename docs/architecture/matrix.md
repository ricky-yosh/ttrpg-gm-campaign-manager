# Which requirements have evidence?

[Architecture](README.md) · **No new app behavior is implemented or verified.** This manual matrix owns product status. Follow [milestone dependencies](milestones.md) and [evidence rules](#evidence-rules). The [PR comparison](projections.md) omits cases outside the journeys file.

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| Blood launch, IPC and cancellation | [Owner](owner.md) | [B on both targets](gates.md) | Blocked on a qualified Blood toolchain |
| Embedded storage, binding and durability | [Save](save.md) | [T including flush faults and power loss](gates.md) | Blocked B and binding qualification |
| Rune window and callback lifetime | [GM and player surfaces](presenter.md) | [R on a Mac](gates.md) | Blocked B and Rune integration |
| One writer, endpoint identity, shutdown and restart | [Owner](owner.md) | [J1-S.1, J1-S.2](storage-checks.md#one-owner) | Blocked B/T |
| Linked prep, roster, map and atomic encounter edits | [Model](model.md) · [Save](save.md) | [J1.1](journeys.md#j1-save-and-reopen) · [J1-S.3, J1-S.4](storage-checks.md#guarded-records) | Blocked B/T |
| Durable reopen with Activity and empty stacks, media faults | [Save](save.md) · [History](history.md) | [J1.2, J1.3](journeys.md#j1-save-and-reopen) | Blocked B/T |
| Copy upgrade and rollback by admitted format | [Migration](migration.md) | [J1.4](journeys.md#j1-save-and-reopen) | Blocked B/T and a qualified source reader |
| Representative campaign review | [Scope](../../README.md#historical-builds-and-references) | [J1.5](migration.md#representative-campaign-review) | Blocked B/T/R, supported format and GM authorization |
| Safe admission, quarantine, restore and asset lifetime | [Admission](migration.md#format-and-compatibility) · [Recovery](save.md#failure-semantics) · [Retention](history.md#old-map-images) | [J1-S.5, J1-S.6, J1-S.7](storage-checks.md#recovery-and-media) | Blocked B/T |
| Session-only guarded Undo and Redo | [Commit protocol](save.md#commit-protocol) | [J1-H.1](journeys.md#j1-history-controls) | Blocked B/T |
| Settings → Clear Activity and Clear Undo/Redo | [History](history.md) · [Cutoff propagation](sync.md#committed-changes) | [J1-H.2, J1-H.3](journeys.md#j1-history-controls) | Blocked B/T/R |
| Activity, reversal and journal limits, asset release and receipt retries | [Budgets](history.md#one-journal-different-lifetimes) · [Assets](history.md#old-map-images) · [Receipts](save.md) | [J1-H.4, J1-H.5](journeys.md#j1-history-controls) | Blocked B/T |
| Contract negotiation, denial, guarded retries and large transfers | [Wire](rpc.md#wire-contract) · [Watch](sync.md#subscribe-without-a-gap) | [J2-S.1, J2-S.2, J2-S.3](service-checks.md#contract-and-delivery) | Blocked B/T |
| Scoped access, actor declarations and missed clears | [Catalog](rpc.md#catalog-boundaries) · [Visibility](sync.md#committed-changes) | [J2-S.4, J2-S.5](service-checks.md#scope-and-visibility) | Blocked B/T and caller binding for scoped access |
| CLI-first and GUI-first trusted attach, draft close | [Owner](owner.md) · [Drafts](save.md#failure-semantics) | [J2.5](journeys.md#j2-observe-an-agent) | Blocked B/T/R |
| CLI discovery and committed changes | [RPC](rpc.md) · [Typed feed](sync.md#committed-changes) | [J2.1](journeys.md#j2-observe-an-agent) | Blocked B/T/R |
| Reconnect, ambiguous replies and draft conflicts | [Watch](sync.md#subscribe-without-a-gap) · [Drafts](sync.md#protect-the-draft) | [J2.2, J2.3, J2.4](journeys.md#j2-observe-an-agent) · [J2-L.6](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Visible emphasis and quiet offscreen command-bar cue | [Follow](follow.md#one-rule-for-every-target) | [J2-L.1, J2-L.2](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Timing, cue controls, bursts, reduced motion and pending edits | [Controls](follow.md#follow-controls) · [Commit filter](sync.md#committed-changes) | [J2-L.3, J2-L.4, J2-L.5](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Top command search, keyboard access and pinned live rows | [Agent Activity](follow.md#open-and-pin-activity) | [J2-L.9](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Canonical Map, supported Scene replay and geometry fallback | [Replay](follow.md#agent-activity-and-map-replay) · [Retention](history.md) | [J2-L.8](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Private comparisons and pop-out routing | [GM boundary](follow.md#gm-only) · [Inspector](follow.md#agent-activity-and-map-replay) · [Presenter](presenter.md) | [J2-L.7, J2-L.10](journeys.md#j2-live-comparisons) · [Mac](display.md) | Blocked B/T/R/D |
| Authorized transaction expansion and hidden metadata | [Filtering](audit.md#filter-before-paging) | [J2-A.1, J2-A.2](journeys.md#j2-history-privacy) | Blocked B/T and caller binding |
| Stale access, bounded pages, checkpoint and token failures | [Discovery](rpc.md#history-discovery) · [History query](audit.md) · [Local trust](owner.md) | [J2-A.3, J2-A.4, J2-A.5](journeys.md#j2-history-privacy) | Blocked B/T and caller binding |
| Explicit publication, frozen Pause, ordering, safety stops and blank re-arm | [Presenter](presenter.md) · [Reconnect](presenter.md#idle-and-reconnect) | [J3](journeys.md#j3-reveal-a-clue) | Blocked B/T and an ordered test sink |
| Tear adapter qualification and leak replay (E) | [Test channels](tear.md#test-channels) | [J3-T.1](tear.md#qualification-and-replay) | Blocked B/T and a pinned harness |
| Generated Presenter privacy runs | [Model](tear.md#actions-and-oracle) | [J3-T.2](tear.md#qualification-and-replay) | Blocked B/T/E |
| Physical audience output and routing (D) | [Presenter](presenter.md) | [J3-D.1, J3-D.2, J3-D.3](display.md#physical-checks) | Blocked B/T/R, distribution build and projector |
| Puzzle confinement and cleanup (H) | [Puzzle boundary](puzzles.md) | [J3-P.1](puzzles.md#puzzle-checks) | Blocked B and a Mac helper |
| Temporary GM-operated puzzle through Resume | [Puzzle still](puzzles.md) · [Presenter](presenter.md) | [J3-P.2](puzzles.md#puzzle-checks) | Blocked B/T/R/H/D |

## Live maps

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| Guarded move or stroke, complete inverse required, safe retries including Undo and Redo | [Commit and reverse](map-edits.md#commit-and-reverse) | [J1-M.1, J1-M.2, J1-M.3, J1-M.4](map-checks.md#owner-commands) | Blocked B/T, test build for rollback |
| GM-only preview, cancel and release | [Map gestures](map-edits.md#preview-and-release) | [J2-M.1](map-checks.md#gm-gestures) | Blocked B/T/R |
| CLI refreshes the visible pin without interrupting notes | [Open Map](map-edits.md#apply-a-remote-pin-move) · [Typed feed](sync.md#committed-changes) | [J2-L.2](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Reveal, re-arm and idle repaint on a real projector | [Player surface](presenter.md#idle-and-reconnect) | [J3-D.4, J3-D.5, J3-D.6](display.md#live-map-checks) | Blocked B/T/R, distribution build and projector for D |
| Live session traffic, responsiveness and idle work | [Trial budgets](../research/live-map-benchmark.md#decision-rule) | [J3-M.1](map-checks.md#workload-budget) | Blocked B/T/R and Mac lab. Physical output needs D. Energy pending qualified metering |

## Debug and diagnostics

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| Repeatable, isolated test setup | [Debug](debug.md#disposable-setup) | [J1-S.8](diagnostic-checks.md#disposable-setup) | Blocked B/T and a test build |
| Distribution excludes Debug, Tear and test fixtures and rejects direct test requests | [Build boundary](debug.md#one-named-fault) · [CLI](rpc.md#local-cli-boundaries) | [J2-S.6](diagnostic-checks.md#release-boundary) | Blocked B/T and paired development and distribution builds |
| Confirmed save failure, private output and restart evidence | [Fault](debug.md#one-named-fault) · [Presenter](presenter.md#serialized-transitions) · [Report](diagnostics.md) | [J1-S.9](diagnostic-checks.md#save-and-restart) | Blocked B/T, test build and ordered sink. Generated replay also needs E |
| Offline, single-incident CLI export and bounded private logs | [Error identity](rpc.md#error-identity) · [Diagnostics](diagnostics.md) | [J2-S.7, J2-S.8](diagnostic-checks.md#offline-report) | Blocked B/T and a distribution build |
| Later Copy Diagnostics preview, explicit copy, cancellation and display privacy | [GM window](diagnostics.md#later-gm-window) · [Presenter](presenter.md) | [J2-S.9](diagnostic-checks.md#copy-in-the-gm-window) | Blocked B/T/R/D and a distribution build |

## Evidence rules

Record each linked ID separately. For J3, keep one procedure ID and record the result of each step by number and specification revision. Require every listed check, including negative paths. Retain IDs when reordering. Keep deterministic delivery, generated replay and physical display evidence separate. All three are needed for a player privacy claim. Record unavailable options as unsupported. A skipped case supplies no passing evidence.

**Proposed** means a contract exists. **Blocked** names a missing prerequisite such as a [stack or hardware gate](gates.md). **Implemented** requires a linked code revision and runnable build. **Verified** requires a passing record for the exact build and target with fixture, commands, tool versions, expected and observed results and retained artifacts. A changed build or contract needs fresh evidence for affected cases. Link failures and reopen affected decisions. Do not promote a row from an upstream claim, a legacy run, a plan or a documentation check.

The [workspace trials](../research/workspace.md) remain research outside these milestones.

Next → [Acceptance journeys](journeys.md) · [Qualification gates](gates.md)
