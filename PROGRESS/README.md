# Campaign GM progress

[Product brief](../README.md) · [Delivery order](../docs/architecture/milestones.md) · [Requirements](../docs/architecture/matrix.md) · [Dependency queue](queue.md)

## Where to resume

Use `codex/dev` for the local beta. [The integration log](log.md) records
source revisions, checks and limits. [The queue](queue.md) links all 53
requirements to the acceptance steps and dependencies. Feature work can
proceed while specialist qualification is outstanding.

1. Start with [the beta guide](../docs/beta.md) and the [remaining work](log.md#open-work). Keep a single writer for CLI and desktop.
2. Run `scripts/test.sh pkg/NAME` on a prepared checkout and the matching process case when a boundary changes.
3. Use `scripts/test.sh --smoke` with both builds for a periodic CLI, permission, rollback and player privacy check.
4. Keep physical displays, power loss, exhaustive exploration and extended performance measurements on the [manual QA list](log.md#deferred-and-manual-checks). Leave existing campaigns closed.

## Local branches

This is a work allocation snapshot from `git worktree list` on 2026-12-23 UTC.
Only `codex/dev` is active. All worker tips are ancestors of the integration
branch. Check `git branch --no-merged codex/dev` before resuming integration.
A branch name shows no passing evidence.
The storage branch implements `pkg/storage` using Blood’s native `pkg/bsqlite` engine.

| Area | Branches |
| --- | --- |
| Integration, progress and checks | `codex/dev`, `codex/ledger`, `codex/ci` |
| GM forms and Linux | `codex/qualification`, `codex/linux` |
| Owner, IPC, storage and package lifecycle | `codex/runtime`, `codex/ipc`, `codex/storage`, `codex/package`, `codex/mediatest` |
| Records, launcher, puzzle view, history and access | `codex/model`, `codex/history`, `codex/audit` |
| Protocol, clients and recovery | `codex/wire`, `codex/cli`, `codex/sync`, `codex/client` |
| Live maps and proposed authoring | `codex/maps`, `codex/structure`, `codex/roads`, `codex/artwork`, `codex/bench` |
| Presentation, diagnostics and independent tests | `codex/presenter`, `codex/diagnostics`, `codex/debugdriver`, `codex/verification`, `codex/replay` |
| Blood desktop, player and puzzles | `codex/desktop`, `codex/player`, `codex/puzzle` |

## Updating a result

Edit one row in [the queue](queue.md) and link its evidence. Record partial progress
by target in that cell or link a detailed run record. Keep verification separate from feature delivery. A prerequisite describes what is
needed to close a row. It does not prevent independent probes or implementation work.

- **Scope** follows the [matrix](../docs/architecture/matrix.md#evidence-rules). `accepted` tracks chosen behavior or delivery order, `proposed` a design or test, `candidate` an alternative or trial value, and `deferred` later work. Scope and execution are independent. A test result alone cannot approve a design.
- **State** starts `pending` or `blocked`. Record the missing prerequisite in `Needs` or name the blocker. Use `active` for work underway. Use `manual` for deferred QA, with a reason and no passing credit. `implemented` requires a linked code revision and reproducible build. `verified` requires a linked passing record for that scope and all prerequisites. Link failures as `failed`. Mark unavailable options `unsupported` with the reason. Neither counts as a pass.
- **Evidence** identifies the exact source, spec and build revisions, OS and architecture, pinned tools, engine, commands, fixture, expected and actual observations, counts and retained artifacts. Keep original and reduced failures, identity, seeds, tokens or schedules, manifests and captures under the [replay rules](../docs/architecture/verification.md#what-counts). Reopen affected rows and their dependents after a change or counterexample. Never include campaign data or secrets.

Run `python3 scripts/check-coverage.py` and `python3 scripts/check-doc-links.py`
from the repository root. The [coverage check](../scripts/check-coverage.py) compares
all matrix tables, architecture case definitions, J3 step numbers and gates with
the queue and checks its dependencies. It verifies that each case ID in a matrix
verification cell links to the heading that defines it, including cases on
separate pages such as [diagnostics](../docs/architecture/diagnostic-checks.md).
It cannot assess the quality of a run, prove that the product brief is
exhaustive or grant runtime credit.
