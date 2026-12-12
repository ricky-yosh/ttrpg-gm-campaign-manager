# TTRPG GM Campaign Manager

A local-first workspace for an in-person game master. Prepare the campaign,
run the session on a Mac, and show players only what you choose on a separate
read-only projector display. Players don't need their own devices.

## Start here: clean-sheet architecture research

Read the [architecture decisions and acceptance journeys](docs/architecture/README.md).

The next version is a clean-sheet design. The intended stack is a **Blood
backend, local Turso storage, and a Rune frontend in Blood**. macOS is the
product target; Linux is for cloud development and headless checks. The
current Rust/Rune app and the older React/Tauri app are references for
workflows and data compatibility, not blueprints for screens or architecture.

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

## Existing implementation and references

The [native Mac port](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/3)
is a Rust/Rune test build, not the proposed Blood app. Use a disposable
campaign or a verified copy for testing. In Campaign GM, use **Open existing
.campaign folder** and select the entire package, not just its database.
Physical projector and representative campaign acceptance are separate checks.

The links below are pinned to the prior implementation so they remain
readable even while the new planning workspace is being set up:

- [Product decisions and workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md)
- [Presenter and player-safe output](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/player-presentation.md)
- [CLI, JSON-RPC, and campaign packages](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md)
- [TypeScript puzzle runtime research](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/puzzle-runtime-feasibility.md)

License: [Apache-2.0](LICENSE).
