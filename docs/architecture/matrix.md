# Which requirements have evidence?

[Architecture](README.md) · **No new app behavior is implemented or verified.** Following the [Ichor evidence pattern](https://github.com/ricky-yosh/Ichor/blob/ce91c3e/PROGRESS/README.md), track a decision separately from its execution gate.

| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| Linked prep, notes, roster, maps and encounters | [Model](model.md) · [Save](save.md) | [J1](journeys.md#j1-save-and-reopen) | Blocked B/T |
| Offline recovery and package compatibility | [Owner](owner.md) · [Migration](migration.md) | [J1 faults and copies](journeys.md#j1-save-and-reopen) | Blocked B/T |
| Recent Activity, session reversals and Settings clears | [History](history.md) · [Save](save.md) | [J1 controls](journeys.md#j1-history-controls) · [J2 replay](journeys.md#j2-live-comparisons) | Blocked B/T/R |
| Agent discovery, live changes, drafts and reconnect | [RPC](rpc.md) · [Sync](sync.md) | [J2](journeys.md#j2-observe-an-agent) | Blocked B/T/R |
| Authorized target and transaction history | [Query](audit.md) · [Retention](history.md) | [J2 privacy](journeys.md#j2-history-privacy) | Blocked B/T |
| GM-only comparisons without losing position | [Follow](follow.md) · [Typed changes](sync.md#committed-changes) | [J2 comparisons](journeys.md#j2-live-comparisons) · [Mac](display.md) | Blocked B/T/R |
| Explicit publication and frozen Pause | [Presenter](presenter.md) | [J3](journeys.md#j3-reveal-a-clue) · [Tear](tear.md) · [Mac](display.md) | Blocked B/T/E/R |
| Temporary GM-operated TypeScript | [Puzzle boundary](puzzles.md) | [Isolation probe](puzzles.md) · [Mac](display.md) | Blocked B/R and helper confinement |

**Proposed** means a contract exists. **Blocked** names a missing prerequisite in the [gate list](gates.md). **Implemented** requires a linked code revision and runnable build. **Verified** requires a passing record for the exact build and target with fixture, commands, tool versions, expected and observed results and retained artifacts. Link failures and reopen affected decisions. Do not promote a row from an upstream claim, a legacy run, a plan or a documentation check.

Next → [Acceptance journeys](journeys.md) · [Qualification gates](gates.md)
