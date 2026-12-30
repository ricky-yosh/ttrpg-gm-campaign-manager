# Campaign GM agent guide

Campaign GM is an offline Mac app. The GM works privately. Players see only approved output on a separate read-only display. Linux is headless.

## Start one feature

1. Run `git status -sb`, `git rev-parse HEAD` and `git worktree list`. Preserve unrelated changes.
2. Use [GitHub Issues](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues) as the backlog. Read the relevant issue, then inspect the affected implementation for current behavior and tests and contracts for intended behavior. Surface disagreements.
3. Follow the [build guide](docs/builds.md). Use the [CLI examples](cmd/campaign/README.md), [process trials](tests/native/README.md) and [verification guide](tests/verification/README.md) as needed. Use Git history for retired context.

## Work locally

- Use only disposable synthetic fixtures. Never access real campaigns, backups or private data in development or tests. Representative review requires separate GM authorization and a verified backup.
- Installs, migration, staging, commits, destructive Git operations, pushes, publication and PRs require authorization from the active request. Never stage unrelated work. Only approved version tags may publish a release.
- Handle routine work independently. When parallel work helps, use Luna for discovery and Astra for implementation. For significant architecture or high-risk authority, privacy, storage or concurrency changes, request independent Luna review. If unavailable, check locally and disclose the gap.
- Keep changes focused. Restoring retired Rust/Rune or React/Tauri stacks needs an explicit decision. Do not restore Projections.

## Protect the boundaries

- Only the owner opens the live database or writes the package. Bind callers and check permissions on discovery, reads, writes and retries. Keep inherited GM control separate. Labels and keys grant no authority.
- Save atomically. Guard versions. Commit rows, revision, journal and receipt together. On unknown storage outcome stop and recover exclusively with sidecars intact. Reconcile lost replies by receipt. Never replay across epochs.
- Sync privately. Apply commits in order. Suspend stale submissions, preserve drafts and input state, surface conflicts and isolate old epochs. Data reconnect cannot grant control or change Live.
- Review exact pixels and explicitly Publish or Resume. Private input, map edits and puzzle play never publish. Only intentional Live gestures on an approved basis may show intermediate results. Pause holds the last published frame. Deliberate Blank keeps the session open but requires fresh review and Publish. Portraits start image-only.
- Keep private windows off the audience route. Preserve focus, drafts and independent editors. No layout operation may write campaign data.
- Safety stops override Pause and delivery. Clear the audience surface independently, revoke the generation and discard Live, Next and approvals. Reconnect stays blank until trusted Start, fresh staging, review and Publish.
- Deny Debug on ordinary endpoints. Exclude lab tools, hooks, fixtures, models and verification tools from distribution.

## Development loop

**Edit → Check affected code → Focused cached tests → Fix → Independent Luna review → Commit when authorized.**

- Use Blood v0.0.28 only. Follow [setup](docs/builds.md) and read the version-matched Blood coding-agent skill before editing Blood. Fetch once per cache or lock change with `scripts/blood pkg fetch` and, for models, `scripts/verify-models.sh --fetch`.
- Default to `scripts/test.sh pkg/contract` with the affected package or test file. It already runs focused `scripts/blood check` and `scripts/blood lint`, then dev-mode tests with eligible verdict reuse. Run those static commands separately only when stopping before tests. After fixes, rerun affected checks.
- Assign each check to one agent. Share the revision, target, command and result. Reviewers inspect the diff and existing evidence first. Repeat only for changed inputs, failures or coverage gaps. Build during iteration only when the change needs a running binary.

## Build native UI

- Before adding or changing a component, inspect the locked Blood `ui.kit` and `ui` APIs. Prefer their controls, behavior, layout, keyboard handling and accessibility. Consolidate duplicates when the existing behavior and appearance can be preserved.
- Keep Sea Glass editable in [gmstyle](pkg/gmstyle/theme.blood). If a stock component forces its own theme or loses a required interaction, wrap the native primitives thinly in `gmstyle`. Reserve custom interaction code for engine-specific surfaces such as map viewports and gizmos. Avoid parallel frameworks and mechanical replacements.
- Ricky owns design audits. Use current references supplied on the issue and leave visual approval to him. Verify pointer, keyboard, focus, accessible names and layout at narrow and wide sizes before adopting a change across surfaces.

## Verify and hand off

- At integrated milestones the parent runs full uncached `scripts/test.sh`, builds changed targets and owns [qualification](docs/builds.md), including models, matching dev and release builds, [process trials](tests/native/README.md) and release checks. Resolve failures before claiming readiness. Cached passes give no fresh execution evidence.
- For a fresh focused native result use `BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh pkg/contract`.
- For UI work, compare running screenshots and test interactions. Keep the [Mac comparisons](tests/native/mac-comparison.md) until agreement is documented.
- Record open requirements and remaining manual checks in GitHub Issues. Tie evidence to the exact build and target. Keep private traces local. Never infer verification from implementation or treat a screenshot as design approval.
- Run `python3 -B scripts/check-doc-links.py` for docs and `python3 -B -m unittest discover -s scripts/ci` for CI changes.
- Review `git diff --check`, `git diff` and `git status -sb`. Report actual checks, reviews, risks and gaps. Confirm campaign safety, privacy, distribution boundaries and synthetic data only.
