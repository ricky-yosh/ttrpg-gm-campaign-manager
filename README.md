# TTRPG GM Campaign Manager

Campaign GM is a local, offline Mac app operated by the GM at the table.
Players need no devices and see only what the GM
explicitly publishes to a separate, read-only projector.

## Start here: clean-sheet architecture research

Start with the [architecture and workflows](docs/architecture/README.md).
The [delivery order](docs/architecture/milestones.md) is a **Blood backend
with local Turso**, the [regular CLI](docs/architecture/rpc.md) and a separate
[development-only Debug CLI](docs/architecture/debug.md), then the **Rune
frontend written in Blood**. Linux is for cloud development and headless checks.

This repository is documentation only. The Blood starter passed on
[Linux x86-64](docs/research/blood-linux.md) and [Apple Silicon](docs/research/blood-macos.md).
The [verification plan](docs/architecture/verification.md) uses Blood tests and real process checks.
Campaign GM’s [stack probes](docs/architecture/gates.md) and app behavior
remain unverified. Follow the [implementation matrix](docs/architecture/matrix.md)
to the [acceptance journeys](docs/architecture/journeys.md) and
[open choices](docs/architecture/matrix.md#open-choices).
[Projections](docs/architecture/projections.md) compares only a subset of the contracts.
Interactive reports in the PR’s **Artifacts** tab require [separate approval](docs/architecture/projections-native.md).

## Product requirements to carry forward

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
  Only the GM operates [temporary TypeScript puzzle plugins](docs/architecture/puzzles.md).
- [Preview safe diagnostics](docs/architecture/diagnostics.md) offline from
  the regular CLI first. Add explicit Copy in the GM window later. Never upload automatically.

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
in this phase. [Physical projector](docs/architecture/display.md) and
[representative campaign](docs/architecture/migration.md#representative-campaign-review)
acceptance require separate evidence.

These references describe the earlier implementation.

- [Product decisions and workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md)
- [Presenter and player-safe output](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/player-presentation.md)
- [CLI, JSON-RPC, and campaign packages](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md)
- [TypeScript puzzle runtime research](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md)

License: [Apache-2.0](LICENSE).
