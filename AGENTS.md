# Agent guidance

## Current phase: implementation and qualification

Start with [README.md](README.md) for product requirements and historical
references. Check the [progress ledger](PROGRESS/README.md) before changing
a contract. Use the retired Rust/Rune and React/Tauri apps only as workflow
and compatibility references. Do not restore legacy code or touch real campaigns.

- Follow the [delivery order](docs/architecture/milestones.md). Build the Blood
  owner with pure Blood `pkg/bsqlite`, regular JSON-RPC CLI and dev-only Debug
  CLI first. Then integrate Blood Rune using native `pkg/ui` and `pkg/ui/app`.
  Use the pinned Blood v0.0.19 sources for both. Target macOS for play and
  Linux for development and headless checks. Qualify [storage and GUI behavior](docs/architecture/gates.md)
  separately on the specified targets.
- Keep one authoritative campaign state for CLI and GUI clients. Verify how
  an already-open GM window observes a CLI commit, recovers after disconnect,
  and preserves unrelated drafts. GM edits and navigation must never bypass
  explicit publication or alter a paused player view. Apply [safety stops](docs/architecture/presenter.md#idle-and-reconnect)
  even during Pause. Reconnection alone never restores a player frame.
- Use independent Luna research lanes for distinct questions when available.
  Compare alternatives against primary sources. Have a separate reviewer
  challenge the synthesis. Continue through routine choices; surface decisions
  that materially affect the product or architecture.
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

Follow the [verification plan](docs/architecture/verification.md). Use the pinned
`scripts/blood test` and test-only `pkg/verify` in development and CI. Keep a single
independent model per contract. No parallel Tear suite or shipped test tools.
Start with [Presenter privacy](docs/architecture/presenter-checks.md) across
CLI and GUI edits, Pause and Resume. Use trusted GM RPC headlessly, then
repeat on the real Blood GUI after R. Require fresh disposable fixtures and
the real CLI, JSON-RPC owner and ordered sink for E on Linux and macOS.
After qualification rerun affected checks on changes. Preserve original and
shrunk actions, failure identity, tokens or schedules, exact tool versions,
manifests and captures. Keep direct integration and physical checks separate.
