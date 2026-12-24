# Campaign GM agent guide

## First five minutes

1. Read [README.md](README.md) for the product and [the beta guide](docs/beta.md) for the GM workflow.
2. Run `git status -sb`, `git rev-parse HEAD` and `git worktree list`. The [ledger](PROGRESS/README.md)
   lists a past `codex/dev` checkout. Use the [queue](PROGRESS/queue.md) and [milestones](docs/architecture/milestones.md) for priorities.
3. Find your [matrix row](docs/architecture/matrix.md). Read just the owning [decision](docs/architecture/README.md)
   and relevant [journey](docs/architecture/journeys.md) (J1 save/reopen, J2 concurrent edits, J3 reveal).
   For UI work, consult the matching [mockups and interaction videos](docs/design/README.md).
4. From the repo root run `uname -sm`, `python3 --version` and `scripts/blood --version`.
   See [setup](#setup-and-builds) for missing tools or packages. Use only disposable synthetic fixtures.
5. Start with `scripts/test.sh pkg/presenter` on a prepared checkout, substituting the affected
   package. For docs, run the [two validators](#records-and-completion).

## Beta priorities and working agreements

Campaign GM is a local, offline tabletop RPG manager. The GM works privately on a Mac.
Players see only what the GM explicitly publishes to a separate read-only display. Deliver
a usable beta with the full native GUI, linked prep, save/reopen, encounters, maps, concurrent
CLI edits, presentation and GM-operated puzzles. Keep the owner and both CLIs working.

- Implement routine work independently. Diagnose failures, fix causes and report blockers.
  Surface consequential decisions. A prototype cannot settle [open choices](docs/architecture/matrix.md#open-choices).
  When parallel work helps, use Luna for inspection and Astra for implementation.
- Retired Rust/Rune and React/Tauri inform workflow and compatibility only. Restoring either needs an explicit product decision.
- Stay local. Preserve uncommitted work. Dependency installs, migration, staging, commits, destructive
  Git operations, pushes, publication and PRs need authorization from the active request.
  Never stage unrelated files or prepare someone else's commit.
- Never access real campaigns, backups or private campaign data in development or tests.
  [Representative review](docs/architecture/migration.md#representative-campaign-review) needs separate GM authorization and a verified backup.
- For significant architecture changes or high-risk work on caller binding, permissions, private output,
  storage or concurrency, select a Luna reviewer in the host's subagent tool to independently check
  the diff against the contract. If unavailable, continue local checks and disclose the gap.
  Claim only reviews performed. Routine changes need no review.

## Where to change behavior

| Area | Entry points and responsibilities |
| --- | --- |
| Owner | `cmd/owner`, `pkg/ipc` (election and transport), `pkg/runtime` ([caller binding](pkg/runtime/sessions.blood) and [permissions](pkg/runtime/policy.blood)), `pkg/engine` (dispatch and commits) |
| Ordinary CLI | `cmd/campaign`, `pkg/remote` (client), `pkg/catalog` (discovery and grants), `pkg/wire` (JSON-RPC), `pkg/contract` (types) |
| Campaign | `pkg/model` (records), `pkg/history` (reversals), `pkg/audit` (scoped history), `pkg/maps` (live edits), `pkg/structure` and `pkg/roads` (authoring) |
| Persistence | `pkg/lifecycle` (packages), `pkg/vault` (filesystem), `pkg/storage` (pure Blood bsqlite transactions) |
| Native GM | `cmd/launcher`, `cmd/gm`, `pkg/desktop` and `pkg/gm*` (Rune views and tools), `pkg/gmdata`, `pkg/sync` and `pkg/client` (updates and drafts) |
| Player | `pkg/artwork` (public pixels), `pkg/presenter` (approval and delivery), `pkg/routing` (displays), `cmd/player` (receiver window) |
| Puzzles | `pkg/gmpuzzle` (GM), `pkg/puzzlekit` and `pkg/game*` (API and games), `pkg/puzzle` and `pkg/puzzlerun` (catalog, protocol and session), `pkg/puzzlehost` and `cmd/puzzle` (Mac helper) |
| Development | `cmd/labtool` and `cmd/labowner` (Debug), [native process trials and fixtures](tests/native/README.md), `scripts/` (wrappers), `scripts/ci/` (packaging and download checks) |

## Invariants to preserve

- **One [owner](docs/architecture/owner.md) per open campaign.** Only it writes the package or opens its live database.
  GUI and ordinary CLI share its serialized JSON-RPC service. Bind callers to connection, owner, package, campaign and epoch.
  Enforce [access](docs/architecture/rpc.md#catalog-boundaries) on discovery, dispatch, reads and retries.
  Actor labels and operation keys grant no authority. Keep inherited GM control separate from data sockets.
- **[Save atomically](docs/architecture/save.md).** Validate intent and expected versions. Commit rows,
  revision, journal and receipt together before success or notification. Rollback advances nothing.
  Stop serving on an unknown storage outcome and recover exclusively with sidecars intact.
  Reconcile ambiguous writes by receipt before retrying. Never replay across epochs.
- **[Sync privately](docs/architecture/sync.md).** Apply CLI commits in order to the open GM window
  without reload. On data disconnect mark stale and suspend submissions. Reattach, replay or
  resync from a consistent snapshot, then reconcile pending keys. Preserve unrelated drafts,
  composition, focus, caret and camera. Surface conflicts and isolate old drafts on epoch change.
  A data reconnect alone cannot grant control or change Live.
- **[Publish explicitly](docs/architecture/presenter.md).** Build private Next solely from eligible public inputs.
  Require the GM to review the exact pixels and explicitly Publish or Resume. Recheck dependencies
  and require fresh staging and review if stale. Send the player only approved flattened frames,
  never private fields, raw assets or campaign access. Edits, navigation, Undo, Follow and puzzle
  play never publish. Pause freezes Live. Continue current discards Next without another delivery.
- **[Safety stops](docs/architecture/presenter.md#idle-and-reconnect) override Pause and pending delivery.**
  On Stop, control or player loss, unsafe routing, ambiguous delivery or restart, blank independently,
  revoke the generation and discard Live, Next and approvals. Reconnection never restores a frame.
  Re-establish trusted control if lost, Start blank on a safe route, stage, review and Publish.
- Deny [Debug](docs/architecture/debug.md) on ordinary endpoints even in dev. Exclude the lab owner,
  Debug CLI, fault hooks, fixtures, models and verification tools from distribution.

## Setup and builds

Use Python 3 and **Blood v0.0.19**. Build for play on [Apple Silicon macOS 15+ with Xcode Command Line Tools](docs/research/blood-macos.md#set-up-the-toolchain).
For headless Linux x86-64 or ARM64 use [Clang and OpenSSL headers](.github/workflows/campaign.yml)
and put `ld.lld` on PATH for the [Linux linker issue](docs/research/blood-linux.md).

- [`scripts/blood`](scripts/blood) checks host build and store vintage. It defaults to `~/.blood/toolchains/v0.0.19/blood`.
  If missing and authorized, run `scripts/bootstrap-blood.sh` once, then `export BLOOD_BIN="$PWD/build/blood/blood"` per shell.
  Run `scripts/check-blood.sh` for a disposable dev/release starter. This verifies the toolchain only.
- For an unprepared checkout, run `scripts/prepare.sh` with install authorization. It verifies
  [pinned sources](scripts/blood-sources.sh) in `build/blood-src` and populates ignored `pkg/abi`,
  `pkg/bsqlite`, `pkg/image`, `pkg/ui` (Rune) and `pkg/verify`. Never edit these copies.
  Missing `pkg/ui/app` blocks even focused checks through [workspace.blood](workspace.blood).
  Regenerate and review the affected [offline locks](docs/builds.md#reproduce-the-checks) for intentional dependency changes.

| Operation | Command from the repository root |
| --- | --- |
| Development build including Debug | `scripts/build.sh dev` → `build/dev` |
| Release and Mac packaging | `BLOOD_JOBS=1 scripts/build.sh release` produces binaries and `build/release/manifest.json`. Mac builds sign the app ad hoc and verify it. |
| Run on Mac with projector disconnected | `open "build/Campaign GM.app"` |
| [Ordinary CLI](cmd/campaign/README.md) | `build/release/campaign --help` runs alone. Keep the owner beside it for `build/release/campaign --package "$package" types` on a fresh synthetic package. |
| [Debug CLI](docs/architecture/debug.md) | Only `build/dev/campaign-debug --help` runs alone. With both builds, `scripts/test-debug.sh` exercises Debug via inherited lab sockets. |

## Editing Blood

Read the selected compiler's official `share/skill/SKILL.md`. Consult its `references/language.md` or
`scripts/blood guide language` and check features against the pin. Follow adjacent code and
`package.blood` capabilities. Borrow by default, use `mut` for exclusive access and `move` for
transfer. Use typed `needs` and `fails` for services and refinements for meaningful constraints.
Reuse focused modules and preserve public contracts. Avoid speculative abstractions, extra dependencies and unrelated refactors.

Follow the [Blood puzzle guide](docs/puzzle-authoring.md) for a reviewed source release.
Keep old pins and namespaces intact. Run `python3 -I scripts/puzzles.py --check` and review
the lock, display catalog and helper registry. On Mac run `scripts/test.sh --trial puzzle`,
`scripts/test.sh --trial gate-h` and `scripts/test.sh --trial gm` on matching builds.

## Choosing checks

**Use [`scripts/test.sh`](scripts/test.sh) for app tests.** It clears `BLOOD_DB`, sets `BLOOD_SRC`,
disables verdict caching, checks and lints, then runs project `*_tests.blood` natively excluding
`extended`. This avoids v0.0.19 selecting SDK UI tests with unavailable permissions. Packages without
test files get static checks only. With no arguments it also checks the [isolated driver](tests/workspace.blood). Run docs checks separately.

- Narrow to `scripts/test.sh pkg/presenter/receiver_tests.blood`. To isolate one case after those checks,
  use `scripts/blood test --engine native -k 'earliest safety deadline' pkg/presenter/receiver_tests.blood`.
  This skips app test setup. Bare `blood test` also bypasses pin checks.
- Add unit regressions for changed rules and property tests for input ranges. Use one independent
  [model per contract](tests/verification/README.md) for transitions, conformance and deterministic races.
  Run `BLOOD_SRC="$PWD/build/blood-src" scripts/verify-models.sh --focused` as on PRs. Omit the flag for all seven. Keep `pkg/verify` test-only.
  Reuse existing harnesses. Keep original and reduced failures with replay tokens or schedules. No parallel Tear suite.
- With **matching dev and release builds already present**, run one [process trial](tests/native/README.md)
  at a time. Use `scripts/test.sh --trial campaign` for create/edit/save/reopen or
  `scripts/test.sh --trial recovery --case J1-S.6-missing-receipt` for recovery. For reviewed publication
  use `scripts/test.sh --trial reveal --case J3.1`, or `scripts/test.sh --trial gm` for a draft during a CLI edit on Mac.
- Run `scripts/test.sh --smoke` periodically for CLI, owner, permissions, rollback, distribution and reveal.
  `scripts/test.sh --integration` includes those cases in the [full suite](docs/builds.md#reproduce-the-checks).
  Keep [Mac comparison checks](tests/native/mac-comparison.md) until agreement is documented.
- Scale [verification](docs/architecture/verification.md) to risk. Prioritize integrity, caller identity and privacy.
  Keep process, replay and [projector evidence](docs/architecture/display.md) separate. Defer exhaustive models,
  extra permutations, power-loss simulations, hardware, extended benchmarks and repeat qualification to [manual QA](PROGRESS/log.md#deferred-and-manual-checks).
  [Gates](docs/architecture/gates.md) govern readiness claims without blocking beta implementation.

## Records and completion

- Keep the architecture index short. Give each decision one focused page with a takeaway, back link
  and related checks. For coverage changes update matrix, journeys and queue together. Retain IDs.
  Update affected queue rows, link [run evidence](PROGRESS/log.md) and reopen impacted dependents.
- Keep [scope](PROGRESS/README.md#updating-a-result) (`accepted`, `proposed`, `candidate`, `deferred`) separate from state.
  Use `pending` for plans, `active` for work underway, `blocked` with cause and `implemented` for linked, reproducible builds.
  Only mark `verified` with passing prerequisites and [evidence](docs/architecture/verification.md#what-counts)
  for the exact build and target. Link `failed` runs. Explain `manual` (deferred QA) and `unsupported` without passing credit.
- Run `python3 scripts/check-coverage.py` and `python3 scripts/check-doc-links.py`. Neither grants runtime credit.
  [Docs CI](.github/workflows/docs.yml) checks whitespace, links and journey coverage. Do not restore Projections.
  [App CI](docs/builds.md#choose-a-run) runs focused PR checks. Main runs full checks and tests downloaded
  Mac and headless Linux archives. Only [approved version tags](docs/releases.md) can publish a release.
- **Before handoff** confirm the requested behavior, privacy, campaign safety and distribution boundaries.
  Build changed targets, run relevant checks, update docs and evidence, then review `git diff --check`, `git diff` and `git status -sb`.
  Report changes, actual checks and reviews, risks and unverified work. Confirm no real data was used.
