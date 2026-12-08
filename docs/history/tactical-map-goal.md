# Archived tactical-map implementation goal

**Status: historical and completed.** This is the original tactical-map goal
prompt retained for provenance. It is not current product or engineering
authority; use [map requirements](../map-requirements.md), the
[headless core plan](../headless-core-plan.md), and the
[Rust migration checklist](../rust-migration-checklist.md) for current scope
and verification.

---

# Goal: Build headless map tokens, creature identities, and movement previews

Build the next bounded tactical-map workflow in the shared Rust core and public
JSON-RPC/CLI contract. No Rune or React frontend work is included.

The user wants the complete GM toolkit implemented deeply in the core before
moving on to a frontend. This run delivers one substantial workflow, not the
whole map system, a complete bestiary, or a combat engine.

## GM outcome

Through the CLI, a GM or agent can:

1. Place an existing NPC on a map as a token.
2. Create multiple independent enemies from one reusable creature definition
   and place them on a map.
3. Inspect each placement and resolve the character/creature it represents.
4. Preview movement as a ghost endpoint and measured waypoint path while the
   accepted token stays at its original position.
5. Cancel without side effects or commit one undoable move.
6. Remove a placement without deleting its character or creature.
7. Save, terminate, reopen, and recover identities, placements, and accepted
   positions without duplicating records.

Example: Niya and three goblins appear on a calibrated hex map. Moving Goblin A
does not move Goblin B or change the reusable Goblin definition. A movement
preview reports a path and ghost destination but moves nothing until committed.
Undo restores the prior placement in one step.

## Start by establishing the contract

Read `AGENTS.md` and applicable nested instructions, then:

- `docs/map-requirements.md`, especially movement previews, tokens/bestiary/
  enemies, lifecycle, and acceptance journeys M3/M4/M9.
- `docs/maps.md` and `docs/headless-development.md`.
- `docs/data-model.md`, especially bestiary definitions, individual creatures,
  map placements, and creating NPCs from creatures.
- `docs/npc-presentation-design.md` for NPC identity, token artwork, and
  statblock boundaries.
- `docs/headless-core-plan.md` and relevant readiness findings.

Inspect actual domain types, map geometry, validation, history, both persistence
adapters, discovery, and public-contract tests. Record the starting revision and
dirty worktree; preserve unrelated work, including pending regression fixes.

Calibration, units, None/Square/Hex grids, snapping, measured paths, persistent
game sessions, and session reference queries already exist. Do not rebuild them.
The numeric-hardening regressions must remain passing.

Before broad implementation, add a concise "token/movement core slice" section
to `docs/map-requirements.md` describing the concrete identity, placement,
footprint/anchor, lifecycle, and preview/commit contracts for this run.
Distinguish existing requirements, implementation details, and product choices.
Do not silently settle an unresolved combat or encounter policy.

This goal authorizes implementation within its boundaries. Continue routine
work autonomously. Ask only when a meaningful product conflict or unanswered
rule prevents a coherent slice; do not ask the user to choose Rust types or
crate layouts.

## 1. Separate definitions, individuals, and placements

Keep these concepts distinct, without requiring a generic entity framework:

| Concept | Purpose |
| --- | --- |
| NPC | Existing editable campaign character, including notes/statblock/artwork |
| Creature definition | Protected reusable bestiary-like source with stable ID and version/provenance |
| Enemy/creature instance | An individual creature created from a definition, with stable identity and independent instance information |
| Token placement | A map-specific position referring to an NPC or creature instance |

- Resolve references by kind + stable ID, never display name.
- Three creatures from one definition must have distinct instance IDs.
- NPC placements reference the existing NPC; placing one must not create a
  second dossier or duplicate the whole NPC in the map JSON.
- Creature instances retain source ID/version and the starting data needed to
  remain usable offline. Do not rely on a future external library being present.
- Changing one instance's label/notes or moving its placement must not change
  sibling creatures or the protected source.
- Keep identity independent of the current map. Do not decide that an encounter
  owns the creature merely because the old design calls it a participant.
- Do not interpret affiliation as current location or token placement as
  permanent player knowledge.

### Minimal creature-definition support, not a full bestiary project

Provide the smallest public, typed way to create/ingest, list, and get a
campaign-local creature definition so the enemy journey works without raw SQL,
test-only private mutation, or a hardcoded sample library.

Use a deliberately narrow schema for source identity/version, name, token
artwork, and the existing tagged statblock representation. Validate before
acceptance and expose it in discovery. Duplicate/conflicting source versions
must be rejected by default rather than silently overwriting definitions or
existing individuals. Ordinary instance edits cannot edit a source definition.

This local support is not a decision about the eventual shared/global bestiary.
Defer provider adapters, PDF extraction, bulk library synchronization, conflict
merging, and update propagation. Record those as unfinished requirements.

Creating an NPC from a creature while preserving its state remains a documented
future workflow, not something to remove from the vision. It is outside this
run unless essential to its approved identity contract.

## 2. Place, inspect, and remove tokens

- Expose discoverable placement create/list/get/update/remove operations, or
  equivalent coherent actions, targeting an explicit map and source identity.
- Return enough lightweight identity information to distinguish repeated
  enemies, including current display name, source kind/ID, and availability.
  Fetch full dossiers separately; do not embed image bytes in every movement
  result.
- Use the existing normalized map coordinates. Artwork/camera transformations
  must not change saved positions.
- Reuse the map's saved snapping policy, with an explicit per-action override
  consistent with the current geometry contract.
- Specify the first slice's footprint and anchor precisely. A single-cell,
  centre-anchored token is sufficient for this run; do not claim arbitrary
  multi-cell footprint support if anchors have not been defined and tested.
  Keep that limitation explicit and retain the broader footprint requirement.
- Keep token artwork distinct from portrait art. Use the existing NPC token
  image when available; define a missing-art fallback without mutating the NPC
  or silently importing/re-encoding files.
- Resolve the source on creation. Reject missing sources without partially
  creating a placement/creature.
- Document duplicate-placement semantics. Do not silently create a new creature
  when the caller intended another placement of an existing identity.
- Removing a placement leaves the NPC, creature instance, and definition intact.
- Map deletion must handle placements atomically with existing incoming map
  shortcuts; undo restores them. It must not delete linked creatures/dossiers.
- If a stored source is unavailable, inspection preserves the placement's ID
  and context and reports that condition rather than dropping it.
- Existing whole-map update/save paths must preserve the new placement data,
  including clients that omit newly introduced optional fields.

## 3. Ghost movement is a read-only proposal

Provide a query accepting a map/placement identity, ordered movement points,
and the applicable explicit metric/snapping choices.

- Read the accepted starting position from the placement; do not trust a
  caller-supplied start to replace it.
- Document whether the path input includes the start or the core prepends it.
  Reject mismatches rather than quietly inventing part of the path.
- Return current revision, original position, requested/effective waypoint
  path, ghost endpoint, per-segment distances, total, units/metric, and applied
  snapping. No rendering is required.
- Reuse existing snapping and measurement functions. Preserve per-path
  alternating-diagonal state, non-square-image conversions, numeric limits,
  and structured overflow errors.
- No mutation, revision increment, history, asset write, database/WAL change,
  or persistent preview session is needed to inspect or cancel a proposal.
- Cancel can simply discard the proposal; do not create a mutable preview
  subsystem just to support an empty cancel command.
- Previewing does not enforce speed/budgets, find obstacle-free paths, consume
  resources, reveal records, publish output, or record a session visit.

## 4. Commit movement through the same rules

- Require expectedRevision and explicit map/placement identity.
- Recompute/validate the effective path and destination using the same core
  logic as preview. Never accept an unchecked ghost endpoint as authoritative.
- An unchanged revision plus the same inputs must produce the same preview
  and committed endpoint.
- A stale proposal must fail after relevant state changes, including token
  movement, grid/scale changes, or placement removal. Campaign-wide revision
  checks are sufficient; no custom preview-ticket system is required.
- Apply one semantic move and one labeled history entry regardless of waypoint
  count. Undo/redo restores the exact accepted positions.
- A no-op move adds neither history nor revision; cancellation and rejection
  preserve all accepted state.
- Preserve stable identity if the implementation supports placements on
  multiple maps. Atomic cross-map transfer is outside this run; do not simulate
  it with destructive delete/recreate or imply that it is complete.

## 5. Persistence, safety, and core boundaries

- Authoritative identity/placement state and validation live in the shared core.
  The CLI is an adapter, not a second rules implementation.
- Persist definitions, instances, and placements through real Turso and the
  active legacy adapter. Keep required assets portable with the campaign.
- Extend existing compatibility/migration tests. If a version bump is needed,
  old supported packages must still open and save without losing pins, party
  markers, grid/calibration, notes, sessions, backlinks, or workspace data.
- Use explicit typed operations and generated discovery schemas. Do not expose
  arbitrary SQL or unvalidated JSON writes as the public authoring API.
- Apply compound create-instance-and-place operations atomically if exposed.
  A rejected placement must not leave an unintended orphan instance.
- Accepted edits use expectedRevision and bounded labeled history. Prove
  creation, edits, removal, compound rollback, redo truncation, and no-ops.
- Keep operation sizes/geometry work bounded. Do not enumerate grid cells for
  paths or reintroduce the previous numeric failures.
- All endpoints are GM-only in this run. A hidden-looking token is not a
  player-safe projection; do not publish anything or claim visibility safety.
- Do not introduce networking, a daemon, cloud storage, or a runtime dependency
  on an AI service or third-party bestiary.

## Acceptance journeys

Use the real CLI/host and temporary campaigns, supplemented by focused units:

1. Discover typed source-definition, instance, placement, preview, and movement
   operations, correctly classified as queries/mutations.
2. Create an NPC with token art, a local Goblin definition, and three distinct
   individuals. Place them and resolve identities without duplicating the NPC.
3. Change one creature's instance information and move its token; siblings,
   source data, and unrelated records remain unchanged.
4. Preview/cancel paths on None, Square, and both Hex orientations, with snap
   on/off and nonzero grid offsets. Verify the original token stays put.
5. Commit the same proposal and compare endpoints/distances, then undo/redo in
   one step. Cover repeated waypoints, zero/no-op movement, uncalibrated maps,
   physical versus cell metrics, and alternating-diagonal continuity.
6. Attempt stale commits after movement, calibration/grid changes, and removal.
   Assert structured rejection and unchanged state/history/files.
7. Exercise malformed IDs/kinds, missing maps/sources/placements, invalid points,
   excessive paths, numeric precision bounds, and measurement overflow.
8. Remove/undo a placement; its creature and definition remain. Delete/undo a
   map; placements and incoming shortcuts restore without deleting characters.
9. Assert preview/inspection is read-only on both clean and dirty campaigns,
   including unchanged revision, history, database, and WAL.
10. Save, terminate, move a disposable campaign package, reopen, and verify
    identities, artwork, positions, instance independence, and identical
    preview calculations. A second campaign must not see the first's creatures.
11. Verify legacy-adapter round trips and representative old campaign upgrades.
    Do not count only in-memory tests as persistence evidence.

## Execution loop and completion

Inspect → define precise contract → write public regression/acceptance test →
implement the smallest full slice → check failure/history/persistence →
run regressions → update the acceptance notes → continue.

Keep a concise checklist in `docs/map-requirements.md` for this slice. At handoff,
also retain a short "remaining core work" section naming unresolved larger map,
bestiary, faction, session, presentation, and recovery requirements. Do not mark
those finished or drop them merely because they are outside this run.

Do not implement initiative/turns/HP rules, movement budgets, terrain/elevation,
pathfinding/collision/lighting, cones/circles, fog, player knowledge/presentation,
session visits, generic relationship graphs, rich-text mentions, full bestiary
provider imports, Rune/React UI, backups/recovery, or puzzles. Puzzles remain a
deferred plugin-like direction with no selected runtime or storage model.

Do not commit, push, merge, publish, or overwrite unrelated work. Use only
temporary campaigns/copies. Ask about incompatible data changes, requirement
conflicts, or a necessary expansion; state the concrete options and a
recommendation rather than guessing.

### Required checks

From the repository root:

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
cargo test --manifest-path ttrpg-gm-cm-app/src-tauri/Cargo.toml --locked
git diff --check
```

From `ttrpg-gm-cm-app`:

```sh
pnpm lint
pnpm test
pnpm build
```

Run a real CLI identity/placement/preview/commit journey with fresh-process
reopen in addition to tests. Record commands, outcomes, unavailable checks, and
remaining assumptions. Do not infer rendering smoothness or player safety from
headless tests.

Update `docs/maps.md`, `docs/map-requirements.md`, `docs/data-model.md`, and
`docs/headless-development.md` with implemented method names/examples, precise
identity/lifecycle/anchor rules, evidence, and remaining limitations.

Finish with a concise workflow summary, changed files, checks, and unfinished
requirements. **Stop when this slice is verified. Do not start the next goal or
frontend implementation.**
