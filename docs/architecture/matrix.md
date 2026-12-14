# Which requirements have evidence?

[Architecture](README.md) · **No new app behavior is implemented or verified.** Following the [Ichor evidence pattern](https://github.com/ricky-yosh/Ichor/blob/ce91c3e/PROGRESS/README.md), track a decision separately from its execution gate.

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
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
| Private comparisons and pop-out routing | [GM boundary](follow.md#gm-only) · [Inspector](follow.md#agent-activity-and-map-replay) · [Presenter](presenter.md) | [J2-L.7, J2-L.10](journeys.md#j2-live-comparisons) · [Mac](display.md) | Blocked B/T/R and projector |
| Authorized transaction expansion and hidden metadata | [Filtering](audit.md#filter-before-paging) | [J2-A.1, J2-A.2](journeys.md#j2-history-privacy) | Blocked B/T and caller binding |
| Stale access, bounded pages, checkpoint and token failures | [Discovery](rpc.md#history-discovery) · [History query](audit.md) · [Local trust](owner.md) | [J2-A.3, J2-A.4, J2-A.5](journeys.md#j2-history-privacy) | Blocked B/T and caller binding |
| Explicit publication and frozen Pause | [Presenter](presenter.md) | [J3](journeys.md#j3-reveal-a-clue) · [Tear](tear.md) · [Mac](display.md) · [Private report](diagnostics.md#offline-export) | Blocked B/T/E/R and projector |
| Temporary GM-operated TypeScript | [Puzzle boundary](puzzles.md) | [Isolation probe](puzzles.md) · [Mac](display.md) | Blocked B/R and helper confinement |

## Debug and diagnostics

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| Repeatable, isolated test setup | [Debug](debug.md#disposable-setup) | [J1-S.8](diagnostic-checks.md#disposable-setup) | Blocked B/T and a test build |
| Distribution excludes Debug, Tear and test fixtures and rejects direct test requests | [Build boundary](debug.md#one-named-fault) · [CLI](rpc.md#local-cli-boundaries) | [J2-S.6](diagnostic-checks.md#release-boundary) | Blocked B/T and paired development and distribution builds |
| Confirmed save failure, private output and restart evidence | [Fault](debug.md#one-named-fault) · [Presenter](presenter.md#serialized-transitions) · [Report](diagnostics.md) | [J1-S.9](diagnostic-checks.md#save-and-restart) | Blocked B/T, test build and ordered sink. Generated replay also needs E |
| Offline, single-incident CLI export and bounded private logs | [Error identity](rpc.md#error-identity) · [Diagnostics](diagnostics.md) | [J2-S.7, J2-S.8](diagnostic-checks.md#offline-report) | Blocked B/T and a distribution build |
| Later Copy Diagnostics preview, explicit copy, cancellation and display privacy | [GM window](diagnostics.md#later-gm-window) · [Presenter](presenter.md) | [J2-S.9](diagnostic-checks.md#copy-in-the-gm-window) | Blocked B/T/R, distribution build and projector |

Record each linked J1 and J2 case ID separately. A row requires every listed case, including negative paths. Retain the IDs when reordering cases.

**Proposed** means a contract exists. **Blocked** names a missing prerequisite in the [gate list](gates.md). **Implemented** requires a linked code revision and runnable build. **Verified** requires a passing record for the exact build and target with fixture, commands, tool versions, expected and observed results and retained artifacts. Link failures and reopen affected decisions. Do not promote a row from an upstream claim, a legacy run, a plan or a documentation check.

Next → [Acceptance journeys](journeys.md) · [Qualification gates](gates.md)
