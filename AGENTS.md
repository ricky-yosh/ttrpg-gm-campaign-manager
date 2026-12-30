# Campaign GM agent guide

Campaign GM is an offline Mac app. The GM works privately. Players see only approved output on a separate read-only display. Linux is headless.

## Start one feature

1. Run `git status -sb`, `git rev-parse HEAD` and `git worktree list`. Preserve unrelated changes.
2. Choose a Q ID in the [live queue](PROGRESS/queue.md#requirements). Click its title or run `python3 scripts/check-coverage.py --focus Q18` with your ID.
3. Read the [matrix](docs/architecture/matrix.md), owning contract, [design authority](docs/design/revisions.md) and [source audit](docs/audit/README.md). Follow each surface to its code, tests and [run evidence](PROGRESS/log.md). Original designs and UX studies have separate IDs.
4. Check [delivery order](docs/architecture/milestones.md) when prerequisites matter. Use the [beta guide](docs/beta.md) for the GM workflow and the [architecture index](docs/architecture/README.md) for adjacent contracts. A prototype cannot settle [open choices](docs/architecture/matrix.md#open-choices).

## Work locally

- Use only disposable synthetic fixtures. Never access real campaigns, backups or private data in development or tests. [Representative review](docs/architecture/migration.md#representative-campaign-review) requires separate GM authorization and a verified backup.
- Installs, migration, staging, commits, destructive Git operations, pushes, publication and PRs require authorization from the active request. Never stage unrelated work. Only [approved version tags](docs/releases.md) may publish a release.
- Handle routine work independently. When parallel work helps, use Luna for discovery and Astra for implementation. For significant architecture or high-risk authority, privacy, storage or concurrency changes, request independent Luna review. If unavailable, check locally and disclose the gap.
- Keep changes focused. Restoring [retired stacks](docs/research/README.md#historical-builds-and-references) needs an explicit decision. Do not restore Projections.

## Protect the boundaries

- Only the [owner](docs/architecture/owner.md) opens the live database or writes the package. Bind callers and [check permissions](docs/architecture/rpc.md#catalog-boundaries) on discovery, reads, writes and retries. Keep inherited GM control separate. Labels and keys grant no authority.
- [Save atomically](docs/architecture/save.md). Guard versions. Commit rows, revision, journal and receipt together. On unknown storage outcome stop and recover exclusively with sidecars intact. Reconcile lost replies by receipt. Never replay across epochs.
- [Sync privately](docs/architecture/sync.md). Apply commits in order. Suspend stale submissions, preserve drafts and input state, surface conflicts and isolate old epochs. Data reconnect cannot grant control or change Live.
- [Review exact pixels and explicitly Publish or Resume](docs/architecture/presenter.md). Private input, [map edits](docs/architecture/map-access.md) and puzzle play never publish. Only intentional [Live gestures](docs/architecture/live-play.md) on an approved basis may show intermediate results. Pause holds the last published frame. Deliberate Blank keeps the session open but requires fresh review and Publish. [Portraits](docs/architecture/npc-projection.md) start image-only.
- Keep [private windows](docs/architecture/windows.md) off the [audience route](docs/architecture/audience-route.md). Preserve focus, drafts and independent editors. No layout operation may write campaign data.
- [Safety stops](docs/architecture/presenter.md#idle-and-reconnect) override Pause and delivery. Clear the audience surface independently, revoke the generation and discard Live, Next and approvals. Reconnect stays blank until trusted Start, fresh staging, review and Publish.
- Deny [Debug](docs/architecture/debug.md) on ordinary endpoints. Exclude lab tools, hooks, fixtures, models and verification tools from distribution.

## Development loop

**Edit → Check affected code → Focused cached tests → Fix → Independent Luna review → Commit when authorized.**

- Use Blood v0.0.27 only. Follow [setup](docs/builds.md#development-checkout) and [editing rules](docs/builds.md#edit-blood). Fetch once per cache or lock change with `scripts/blood pkg fetch` and, for models, `scripts/verify-models.sh --fetch`.
- Default to `scripts/test.sh pkg/contract` with the affected package or test file. It already runs focused `scripts/blood check` and `scripts/blood lint`, then dev-mode tests with eligible verdict reuse. Run those static commands separately only when stopping before tests. After fixes, rerun affected checks.
- Assign each check to one agent. Share the revision, target, command and result. Reviewers inspect the diff and existing evidence first. Repeat only for changed inputs, failures or coverage gaps. Build during iteration only when the change needs a running binary.

## Build native UI

- Before adding or changing a component, inspect the locked Blood `ui.kit` and `ui` APIs. Prefer their controls, behavior, layout, keyboard handling and accessibility. Consolidate duplicates when the existing behavior and appearance can be preserved.
- Keep Sea Glass editable in [gmstyle](pkg/gmstyle/theme.blood). If a stock component forces its own theme or loses a required interaction, wrap the native primitives thinly in `gmstyle`. Reserve custom interaction code for engine-specific surfaces such as map viewports and gizmos. Avoid parallel frameworks and mechanical replacements.
- Compare the running result with the [approved references](docs/design/revisions.md). Verify pointer, keyboard, focus, accessible names and layout at narrow and wide sizes before adopting a change across surfaces.

## Verify and hand off

- At integrated milestones the parent runs full uncached `scripts/test.sh`, builds changed targets and owns [all qualification gates](docs/builds.md#reproduce-the-checks), including models, matching dev and release builds, [process trials](tests/native/README.md) and release checks. Resolve failures before claiming readiness. Cached passes give no fresh execution evidence.
- For a fresh focused native result use `BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh pkg/contract`.
- For UI work, [compare running screenshots and test interactions](docs/architecture/verification.md#ui-completion). Keep the [Mac comparisons](tests/native/mac-comparison.md) until agreement is documented.
- Keep stable IDs, one contract per decision and the [matrix](docs/architecture/matrix.md), [journeys](docs/architecture/journeys.md), milestones and queue in sync. [Record evidence](PROGRESS/README.md#updating-a-result) per target. Reopen affected dependents. Separate scope, implementation and verification.
- Run `python3 scripts/check-coverage.py`, `python3 scripts/check-doc-links.py` and `python3 -B scripts/test-coverage.py`. These give no runtime credit.
- Review `git diff --check`, `git diff` and `git status -sb`. Report actual checks, reviews, risks and gaps. Confirm campaign safety, privacy, distribution boundaries and synthetic data only.
