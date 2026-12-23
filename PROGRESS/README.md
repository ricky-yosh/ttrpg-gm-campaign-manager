# Campaign GM progress

[Product brief](../README.md) · [Delivery order](../docs/architecture/milestones.md) · [Requirements](../docs/architecture/matrix.md) · [Dependency queue](queue.md)

## Where to resume

Start with the [open prerequisites](queue.md#prerequisites) and [stack gates](queue.md#stack-gates).
Follow `Needs` back to the first unresolved item. The integration baseline includes the
[pinned starter check](../scripts/check-blood.sh) at `0f605be` and the
[shared Blood contracts](../pkg/contract/types.blood) and [tests](../pkg/contract/types_tests.blood)
at `35d0950`. Neither establishes an app gate. Individual branch work remains
pending until integrated and checked on the named target.

1. Qualify B on Linux and macOS. Exercise the owner and the pure Blood `pkg/bsqlite` engine under T, including crash, flush and power-loss cases. Test durable packages and session history with disposable peers.
2. Exercise the regular CLI, then isolated Debug and its exclusion from distribution. Use the trusted GM and ordered sink for [direct J3](queue.md#reveal-a-clue). Keep Debug out of that procedure.
3. Run [generated replay](queue.md#generated-replay) after E qualification. Direct J3, R and D can proceed independently of E. Repeat edits and Pause through the native Blood GUI (`pkg/ui` and `pkg/ui/app`) after both CLIs, headless Presenter and R.
4. Keep [physical D](queue.md#physical-output-and-puzzles), H and later features separate. A privacy claim needs deterministic delivery, generated replay and real audience observations. Keep representative campaigns closed pending separate GM authorization.

## Local branches

This is a work allocation snapshot from `git worktree list` on 2026-12-23 UTC.
Check that command for current locations and heads. A branch name shows no passing evidence.
The storage branch retains its original name. Its target is `pkg/storage`
using the pure Blood `pkg/bsqlite` engine.

| Area | Branches |
| --- | --- |
| Integration, progress and checks | `codex/dev`, `codex/ledger`, `codex/ci` |
| Toolchain and target qualification | `codex/qualification`, `codex/linux` |
| Owner, IPC, storage and package lifecycle | `codex/runtime`, `codex/ipc`, `codex/turso`, `codex/package` |
| Campaign records, history and access | `codex/model`, `codex/history`, `codex/audit` |
| Protocol, clients and recovery | `codex/wire`, `codex/cli`, `codex/sync`, `codex/client` |
| Live maps and proposed authoring | `codex/maps`, `codex/structure`, `codex/roads`, `codex/artwork` |
| Presentation, diagnostics and independent tests | `codex/presenter`, `codex/diagnostics`, `codex/debugdriver`, `codex/verification` |
| Blood desktop, player and puzzles | `codex/desktop`, `codex/player`, `codex/puzzle` |

## Updating a result

Edit one row in [the queue](queue.md) and link its evidence. Record partial progress
by target in that cell or link a detailed run record. Keep the overall row open until
every required target and negative path passes. A prerequisite describes what is
needed to close a row. It does not prevent independent probes or implementation work.

- **Scope** follows the [matrix](../docs/architecture/matrix.md#evidence-rules). `accepted` tracks chosen behavior or delivery order, `proposed` a design or test, `candidate` an alternative or trial value, and `deferred` later work. Scope and execution are independent. A test result alone cannot approve a design.
- **State** starts `pending` or `blocked`. Record the missing prerequisite in `Needs` or name the blocker. Use `active` for work underway. `implemented` requires a linked code revision and reproducible build. `verified` requires a linked passing record for that scope and all prerequisites. Link failures as `failed`. Mark unavailable options `unsupported` with the reason. Neither counts as a pass.
- **Evidence** identifies the exact source, spec and build revisions, OS and architecture, pinned tools, engine, commands, fixture, expected and actual observations, counts and retained artifacts. Keep original and reduced failures, identity, seeds, tokens or schedules, manifests and captures under the [replay rules](../docs/architecture/verification.md#what-counts). Reopen affected rows and their dependents after a change or counterexample. Never include campaign data or secrets.

Run `python3 scripts/check-coverage.py` and `python3 scripts/check-doc-links.py`
from the repository root. The [coverage check](../scripts/check-coverage.py) compares
all matrix tables, architecture case definitions, J3 step numbers and gates with
the queue and checks its dependencies. It cannot assess the quality of a run,
prove that the product brief is exhaustive or grant runtime credit. The
[PR projection](../docs/architecture/projections.md#what-the-counts-cover) tracks a subset.
