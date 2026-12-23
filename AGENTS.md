# Agent guidance

## Beta implementation

Start with [README.md](README.md) for product requirements and historical
references. Check the [progress ledger](PROGRESS/README.md) before changing
a contract. Use the retired Rust/Rune and React/Tauri apps only as workflow
and compatibility references. Do not restore legacy code or touch real campaigns.

- Prioritize a usable beta, including the full native GUI and puzzles. Keep the
  [owner and both CLIs](docs/architecture/milestones.md) working as the GUI grows.
  Use pinned Blood v0.0.19 with pure Blood `pkg/bsqlite` and Blood Rune
  (`pkg/ui` and `pkg/ui/app`). Target macOS for play and Linux for headless checks.
  Keep Debug and verification tools out of distribution.
- Keep one authoritative campaign state for CLI and GUI clients. Verify how
  an already-open GM window observes a CLI commit, recovers after disconnect,
  and preserves unrelated drafts. GM edits and navigation must never bypass
  explicit publication or alter a paused player view. Apply [safety stops](docs/architecture/presenter.md#idle-and-reconnect)
  even during Pause. Reconnection alone never restores a player frame.
- Seek independent Luna review for significant architecture changes or high-risk
  behavior such as caller binding, permissions, private output, storage or
  concurrency. Routine changes need no review. Surface material product choices.
- Keep changes local and use disposable synthetic fixtures. Dependency installs,
  migration, staging for someone else's commit, pushes and PRs require authorization
  from the active request.

## Docs and evidence

Keep the architecture index short. Put one question or decision per focused
Markdown file, with a takeaway, a link back, and links to the next relevant
decisions or tests. Track proposed, blocked, implemented, and verified separately.
Run `python3 scripts/check-coverage.py` and `python3 scripts/check-doc-links.py`.
Link evidence to the exact build and target. A plan supplies no passing result.

## Verification

Use [focused checks](docs/architecture/verification.md) for changed behavior,
core workflows, data integrity, permissions and player privacy. Run targeted
`scripts/blood test` cases and occasional smoke tests on real binaries with
disposable fixtures. Keep one model per contract and `pkg/verify` test-only.

Defer exhaustive models, additional permutations, power-loss simulations,
hardware and projector qualification, extended benchmarks and repeated
qualification. Avoid redundant harnesses. Record deferred checks for manual
QA without crediting a pass. These [gates](docs/architecture/gates.md) govern
claims and do not block beta feature work.
