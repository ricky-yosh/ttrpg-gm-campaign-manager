# TTRPG GM Campaign Manager

A local-first workspace for an in-person game master. Prepare the campaign,
run the session on a Mac, and show players only what you choose on a separate
read-only projector display. Players don't need their own devices.

## Start here: clean-sheet architecture research

Read the [architecture decisions and acceptance journeys](docs/architecture/README.md).
Follow the [milestones](docs/architecture/milestones.md) and [manual evidence matrix](docs/architecture/matrix.md).
[Projections](docs/architecture/projections.md) compares a subset of those contracts.
Interactive reports in the PR’s **Artifacts** tab require separate approval.

The next version is a clean-sheet design. The intended stack is a **Blood
backend, local Turso storage, and a Rune frontend in Blood**. macOS is the
product target. Linux is for cloud development and headless checks. The
Rust/Rune and React/Tauri apps are historical references for workflows and
data compatibility.

This phase is documentation only. Research and recommend the backend and its
contracts before designing the full GUI: who owns campaign state, how edits
are saved and recovered, how the CLI and GUI share one source of truth, and
how the projector gets only approved content. Treat Blood toolchain, Turso
integration, and Rune bindings as qualification gates until tested.

## Product requirements to carry forward

- Prepare and run sessions with linked NPCs, factions, locations, items, story
  threads, and notes. Derive faction member lists from NPC affiliations.
- Run maps and encounters with grids, tokens, and fog. Support short-lived,
  GM-operated TypeScript puzzles; research their runtime and boundary.
- Keep GM information private by default. **Live** is what players see;
  **Next** is private staging. **Pause** holds the current output while the GM
  prepares or navigates. **Resume** reveals the staged content when approved.
- Make agents first-class users through a discoverable CLI. A CLI edit should
  be visible in the GM GUI, with an option to follow what changed without
  losing your place. An edit must not bypass the projector's publish boundary.

## Documentation style

Use this README as the entry point. Create a short architecture index, then
link to focused Markdown files for individual decisions, requirements, and
verification. Each page should say what it covers, link back to its parent,
and point to the next useful page. Keep an evidence-linked progress matrix
that distinguishes proposed, blocked, implemented, and verified. See
[Ichor's progress index](https://github.com/ricky-yosh/Ichor/blob/ce91c3e/PROGRESS/README.md)
for the pattern, not the required size.

## Historical builds and references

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
