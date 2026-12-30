# Campaign GM progress

[Beta guide](../docs/beta.md) · [Delivery order](../docs/architecture/milestones.md) · [Open choices](../docs/architecture/matrix.md#open-choices)

## Where to resume

Start with the [Blood 0.0.27 port](log.md#blood-0027-port), [Sea Glass and statblocks](dossier26.md), the [combined Linux run](finish26.md), [Sea Glass gallery](gallery26.md) and [remaining work](scope26.md).

For earlier results see [Blood 0.0.26](blood26.md), [private views](frames26.md), [private workflows](arrival26.md), [Map comparisons](inspectors26.md), [earlier joined results](joined26.md), [mounted checks](mounted26.md), [proposal choices](fields26.md), [tab docking](docking26.md), [window recovery](restore26.md), and [visual comparisons](sea-glass26.md). Earlier runs include the [0.0.25 checkpoint](inspect29.md), [Debian and Ubuntu results](joined25.md), [Sea Glass retakes](sea-glass25.md) and [workspace results](windows25.md). The [previous Linux integration](dev-linux.md#combined-run) and [editor and process results](dev-interactions.md) cover earlier builds.

1. Find the feature in the [dependency queue](queue.md#requirements). Read its scope, state, prerequisites and evidence by target. A missing qualification limits what you can claim. Independent beta work can continue.
2. Click the title to open its [matrix row](../docs/architecture/matrix.md), or run `python3 scripts/check-coverage.py --focus Q18` with that Q ID. Follow the owning contract, design references, implementation and tests to the acceptance cases. For UI work, use the [comparison procedure](../docs/architecture/verification.md#ui-completion).
3. Read the [source walk](../docs/audit/README.md) and [edition decisions](../docs/design/revisions.md) before copying a layout or changing an old test. For example, [Q33](queue.md#q33) is still private. [Q60](queue.md#q60) adds a distinct public path.
4. Choose a [focused check](../docs/architecture/verification.md) for the change. For a process boundary, use the [native trial index](../tests/native/README.md) with matching builds. Use disposable synthetic fixtures only.

## Find a run

| Question | Evidence |
| --- | --- |
| Which revision includes the completed audit and what has run since? | [Local integration and baseline](log.md#apple-silicon-integration) |
| Did Blood 0.0.23 run on Linux? | [Compiler, verified SDK inputs, replay and race controls](log.md#linux-toolchain-and-race-controls) |
| What reached the lab receiver during an actual Map drag? | [Mounted Live motion](motion25.md) · [Lost reply](release25.md) · [Concurrent Save](release25.md#save-during-a-live-check) |
| Can a CLI edit disturb a maximized Map? | [Blood 0.0.26 comparison](windows26.md) · [Maximize and restore](maximize25.md) |
| Does revoking one reader interrupt another? | [Scoped history and artwork](read-cut25.md) |
| Can an ordinary caller retry a revoked pin edit? | [Move and Undo](pin-revoke25.md) |
| Can a new brush alter a saved copy? | [Texture replacement](brush-copy25.md) |
| Can a retrace change a saved tile? | [Stroke oracle](stroke25.md) |
| Can overpainting clear private input? | [Terrain at a tile boundary](seam25.md) |
| Can a prepared CLI edit overwrite a concurrent rename? | [Reconcile and retry](prepared26.md) |
| Which change did the GM approve? | [Header](reversal-window25.md) · [Plans](plan-reversal25.md) |
| How does a short Map show a private review? | [Plans inspector](plan-inspector25.md) |
| Does Undo restore a stale review? | [Watermill publication and private layers](layers25.md) |
| Can overlapping PNGs survive a restored copy? | [Source and player bytes](overlap25.md) |
| What passed on both x86-64 Linux targets? | [Blood 0.0.25](joined25.md) · [Earlier baseline](linux-native.md) |
| Can a stale ACK confirm a replacement? | [Same frame and digest](replacement25.md) |
| Why did the 2048² trial blank under load? | [Deadline reproduction](render-observer.md) · [Ubuntu renewal failure](render-renewal.md) |
| What did the Linux dependency scan find? | [Ubuntu release and Debian host](linux-dependencies.md) |
| What if artwork removal fails after unlink? | [Settings and recovery](cleanup25.md) |
| Can the GM save a turn and conditions together? | [Encounter and stale actor](initiative25.md) |
| Can the GM save just the linked drafts? | [One grouped receipt](linked-save25.md) · [Private workspace run](linked-save25.md#combined-records-and-workspaces) |
| Where do links go while reading? | [Session reading](session-page25.md) · [Edit](edit-page25.md) · [Split resize](prose25.md) |
| Did the private editor and player checks pass together? | [Joined Linux window check](window-check25.md) |
| Which extra Rune tests ran offscreen? | [CLI with a mounted GM](observation25.md) · [Shared styling](style25.md) · [Reconnect](reconnect25.md) · [Prerequisites](rune-linux.md) |
| What did the UI audit establish? | [Source and design checks](log.md#pre-implementation-ui-audit) · [Blood migration limits](../docs/audit/concurrency.md) |
| Which regressions did the beta audit reproduce? | [Linux fixes, checks and an unexplained refusal](beta-audit.md) |
| Can a portrait obscure another editor? | [Portrait inspection and keyboard return](slot25.md) |
| Did the native process drivers reproduce earlier observations? | [Linux trials](native-tests.md) · [Apple Silicon comparisons](native-tests.md#apple-silicon-comparisons) |
| What happens if a private puzzle window closes while composing? | [Interrupted return](puzzle-return25.md) |
| What did the Mac helper and hidden GM window exercise? | [Native puzzle checks](native-puzzles.md#integrated-mac-checks) · [Qualification limits](native-puzzles.md#qualification-limits) |
| Which build ran, and what still needs manual testing? | [Integration log](log.md) · [Deferred and manual checks](log.md#deferred-and-manual-checks) |

## Updating a result

Keep the ID stable. Update its [queue row](queue.md) with the state, evidence or blocker for each affected target. Use the [matrix definitions](../docs/architecture/matrix.md#evidence-rules) for scope and state. A successful experiment cannot approve an open choice.

- Record source and spec revisions, build, OS, architecture, tools, engine, fixture and commands. Compare expected and observed results, include counts and link retained artifacts. Follow the [evidence and replay rules](../docs/architecture/verification.md#what-counts) for failures too. Exclude campaign data and secrets.
- Keep the matrix’s backend, CLI and GUI notes aligned with the affected surfaces. When coverage changes, update the owning cases, [journeys](../docs/architecture/journeys.md), matrix and queue together. Reopen affected rows and dependents after a change or counterexample.
- Run the [documentation checks](../docs/builds.md#reproduce-the-checks) from the repository root. They check links, case routes and dependencies. They grant no runtime credit.

## Local branches

The [pre-squash assignments](log.md#local-branches) are historical. Start new work from the current integration baseline.
