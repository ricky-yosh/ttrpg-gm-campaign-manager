# TTRPG GM Campaign Manager

Campaign GM is a local, offline Mac app operated by the GM at the table.
Players need no devices and see only what the GM
explicitly publishes to a separate, read-only projector.

## Try the beta

To run without compiling, [download a verified build](docs/builds.md#download-a-build).
Choose the native app for Apple Silicon or the headless owner and CLI for
Linux x86-64. Development Mac builds use an ad hoc signature.

### Build from source

Build on an Apple Silicon Mac with Xcode command line tools and Python 3.
Use a new campaign on local storage. Leave earlier campaigns and backups
closed. The beta does not import legacy packages.

```sh
scripts/bootstrap-blood.sh
export BLOOD_BIN="$PWD/build/blood/blood"
scripts/prepare.sh
BLOOD_JOBS=1 scripts/build.sh release
open "build/Campaign GM.app"
```

Choose a folder, enter a name and select **Create and open**. The
[beta guide](docs/beta.md) walks through prep, maps, a concurrent CLI edit
and private review. Keep the projector disconnected for the first session.
Physical audience output still needs manual QA.

The [regular CLI](cmd/campaign/README.md) in `build/release` and the
[native Blood Rune app](pkg/desktop/window.blood) use the same
[local owner](pkg/runtime/owner.blood). The owner writes the campaign through
pure Blood `pkg/bsqlite`. The GUI uses `pkg/ui` and `pkg/ui/app`. Only the
GM can publish to the separate player process. Linux builds provide the
headless owner and CLI. The [Debug CLI](docs/architecture/debug.md) requires a development build.

The scripts pin Blood v0.0.19 and check the compiler and package sources.
If that release is installed under `~/.blood/toolchains/v0.0.19`, omit
the first two commands. See [the build and test notes](docs/beta.md#building-and-checking-changes),
the [process trial index](tests/native/README.md)
and [toolchain evidence](docs/architecture/gates.md). Maintainers can
[run the pipeline](docs/builds.md#choose-a-run) or [prepare a release](docs/releases.md).

[Architecture](docs/architecture/README.md) · [Milestones](docs/architecture/milestones.md)
· [Matrix](docs/architecture/matrix.md) · [Journeys](docs/architecture/journeys.md)
· [Progress and blockers](PROGRESS/README.md) · [Open choices](docs/architecture/matrix.md#open-choices)

## Product requirements

- [Prepare and save](docs/architecture/model.md) linked NPCs, factions, locations,
  items, threads, sessions and notes. Derive membership from NPC affiliations.
  [Undo and Redo](docs/architecture/history.md) last for one campaign owner
  session. Bounded Activity can survive reopening.
- Run encounters on [maps](docs/architecture/map-edits.md) with grids, pins,
  tokens and fog. Preview token drags locally and commit one undoable move
  on release. Send one batch of changed row spans per fog stroke.
  The packed mask remains a [candidate](docs/research/fog-payloads.md).
- Extend the same [Map tab](docs/architecture/map-authoring.md) so GMs and
  agents can build, revise and clean up maps. The [proposed design](docs/architecture/map-decision.md)
  keeps buildings editable, refits modular roads and separates accepting a
  change from publishing it to the table.
- Give agents a discoverable CLI. JSON-RPC is the default. An accepted edit
  [updates the open GM view](docs/architecture/sync.md) without moving focus,
  losing drafts or publishing. [Follow](docs/architecture/follow.md) controls feedback.
- Keep GM data private by default. [Pause](docs/architecture/presenter.md)
  holds Live while the GM stages Next. Resume reveals only the reviewed frame.
  An unchanged player frame requires no app redraws. Safety stops override Pause.
  After display loss or restart, stay blank until the GM re-arms and publishes.
  Play [Nine Lanterns or Rune Pairs](docs/beta.md#run-a-private-puzzle)
  privately. Reuse a [Blood puzzle package](docs/puzzle-authoring.md) with
  different clues and presets across campaigns. Only the GM can stage a still.
- [Preview safe diagnostics](docs/architecture/diagnostics.md) offline through
  the regular CLI or **Settings → Copy Diagnostics**. Copy requires a separate
  action. Reports stay local.

## Documentation style

Use this README as the entry point. Create a short architecture index, then
link to focused Markdown files for individual decisions, requirements, and
verification. Each page should say what it covers, link back to its parent,
and point to the next useful page. Keep an evidence-linked progress matrix
that distinguishes proposed, blocked, implemented, and verified. See
[Ichor's progress index](https://github.com/ricky-yosh/Ichor/blob/ce91c3e/PROGRESS/README.md)
for the pattern, not the required size.

## Historical builds and references

Use the retired Rust/Rune and React/Tauri apps only for workflow and migration evidence.
The [native Mac port](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/3)
was a Rust/Rune test build. [The reset](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/4)
removed both apps. The [old picker](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/9f78cf259400538c87b39a82ce38450f37e91920/apps/campaign-native/src/main.rs#L494)
expected the entire `.campaign` folder. Use only disposable synthetic fixtures
for development. [Physical projector](docs/architecture/display.md) and
[representative campaign](docs/architecture/migration.md#representative-campaign-review)
acceptance require separate evidence.

These references describe the earlier implementation.

- [Product decisions and workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md)
- [Presenter and player-safe output](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/player-presentation.md)
- [CLI, JSON-RPC, and campaign packages](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md)
- [TypeScript puzzle runtime research](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md)

License: [Apache-2.0](LICENSE).
