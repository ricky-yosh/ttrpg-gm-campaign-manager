# Agent guidance

## Current phase: architecture research

Start with [README.md](README.md) for product requirements and historical
references. This is a clean-sheet, docs-only phase. The Rust/Rune and Tauri
implementations are sources for real workflows and data compatibility, not
design constraints. Do not restore legacy code or touch existing campaigns.

- Follow the [delivery order](docs/architecture/milestones.md). Research the Blood
  backend and local Turso, regular JSON-RPC CLI and dev-only Debug CLI first.
  The Rune GUI in Blood comes later. Target macOS for play and Linux for cloud
  and headless checks. Treat the compiler, DB integration and bindings as
  unverified until demonstrated.
- Design one authoritative campaign state for CLI and GUI clients. Specify how
  an already-open GM window observes a CLI commit, recovers after disconnect,
  and preserves unrelated drafts. GM edits and navigation must never bypass
  explicit publication or alter a paused player view. Apply [safety stops](docs/architecture/presenter.md#idle-and-reconnect)
  even during Pause. Reconnection alone never restores a player frame.
- Use independent Luna research lanes for distinct questions when available.
  Compare alternatives against primary sources. Have a separate reviewer
  challenge the synthesis. Continue through routine choices; surface decisions
  that materially affect the product or architecture.
- No app implementation, dependency installs, migration, staging for someone
  else's commit, pushes, or PRs unless the active request authorizes them.

## Docs and evidence

Keep the architecture index short. Put one question or decision per focused
Markdown file, with a takeaway, a link back, and links to the next relevant
decisions or tests. Track proposed, blocked, implemented, and verified separately.
Check links and state exactly what evidence exists; plans aren't test results.

## Model-based testing

Use [Anomaly Tear](https://github.com/anomalyco/tear) in development and CI,
not the shipped runtime. Plan a headless pilot against the real CLI/JSON-RPC
using disposable fixtures. Start with Presenter privacy and pause/resume across
CLI and GUI edits. Qualify the runner once Blood is usable; don't assume native
bindings. Once verified, run relevant tests for changes to covered workflows
and preserve shrunk actions, replay tokens, and tool versions for regressions.
