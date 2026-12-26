# Campaign GM research

[Architecture](../architecture/README.md) · [Open choices](../architecture/matrix.md#open-choices) · [Work queue](../../PROGRESS/queue.md#open-choices)

Use these studies for alternatives, tradeoffs and reproducible observations.
Follow the linked contracts for beta behavior and the [progress guide](../../PROGRESS/README.md#find-a-run) for application evidence.

## Open questions

| Question | Studies and limits | Owning contract |
| --- | --- | --- |
| Which workspace preferences should persist? | [Preset and pin recall trials](workspace.md) | [Workspaces](../architecture/workspaces.md) · [Follow](../architecture/follow.md#follow-controls) |
| Should failure recording start enabled? | [Recording tradeoffs and fixture options](debug-and-diagnostics.md) | [Local log](../architecture/diagnostics.md#bound-the-local-log) |
| Could a browser host puzzles? | [Browser alternatives](../architecture/puzzles.md#candidate-runtime) require a new isolation decision. | [Native helper](../architecture/puzzles.md#beta-runtime) |
| Would a binary protocol help? | [Codec options](rpc-codecs.md) · [Wire experiments](codec-wire.md) · [Linux byte counts](codec-bytes.md) | [JSON-RPC](../architecture/rpc.md#wire-contract) |
| When does fog need a packed mask? | [Live updates](live-map-updates.md) · [Synthetic payload sizes](fog-payloads.md) | [Map gestures](../architecture/map-edits.md#preview-and-release) |
| What does a session cost on battery? | [Replay plan](session-replay.md) · [Mac measurements](session-measurement.md) · [Map benchmark plan](live-map-benchmark.md). No energy result. | [J3-M.1](../architecture/map-checks.md#workload-budget) |

## Toolchain evidence

- The [Mac](blood-macos.md) and [Linux](blood-linux.md) starter checks record the compiler and linker environments. Use the [project build instructions](../builds.md#development-checkout) for Campaign GM.
- The [Blood verification study](blood-verification.md) superseded the proposed Tear host. The [child process probe](blood-process.md) reduced one synthetic failure. See [runner results by target](../../PROGRESS/queue.md#blood-verification) and the separate [Gate E replay criteria](../architecture/presenter-checks.md#qualification-and-replay).

## Historical builds and references

The [post-merge audit](post-merge-audit.md) and [architecture audit](architecture-audit.md)
describe earlier specifications and retired reporting tools. Their counts apply
only to those revisions. The [current matrix](../architecture/matrix.md)
and [coverage check](../../scripts/check-coverage.py) supersede those inventories.
[Ichor’s progress index](https://github.com/ricky-yosh/Ichor/blob/ce91c3e/PROGRESS/README.md)
informed the original documentation layout.

Use the retired Rust/Rune and React/Tauri apps only for workflow and migration evidence.
The [native Mac port](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/3)
was a Rust/Rune test build. [The reset](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/4)
removed both apps. The [old picker](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/9f78cf259400538c87b39a82ce38450f37e91920/apps/campaign-native/src/main.rs#L494)
expected the entire `.campaign` folder.
For current rules see [package admission](../architecture/migration.md#format-and-compatibility)
and [native Blood puzzles](../architecture/puzzles.md#beta-runtime).

- [Product decisions and workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md)
- [Presenter and player-safe output](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/player-presentation.md)
- [CLI, JSON-RPC, and campaign packages](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md)
- [TypeScript puzzle runtime research](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md)
