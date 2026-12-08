# Documentation guide

## Current authority

- [Product decisions](product-readiness/decisions.md) records owner-approved
  behavior and unresolved product questions. Historical recommendations are
  clearly labeled and do not override later decisions.
- [Native requirements audit](native-requirements-audit.md) is the independent
  evidence index and summarizes current parity and release gates.
- [Native consolidation audit](native-consolidation-audit.md) records the
  independently reviewed cleanup, compatibility assessment and build results.
- [Rust migration checklist](rust-migration-checklist.md) maps product
  requirements to implementation evidence and remaining gaps.
- [Headless core plan](headless-core-plan.md) and
  [backend architecture](backend-architecture.md) describe the Rust/Rune
  architecture. The superseded source document is retained as
  [historical backend architecture](history/backend-architecture-legacy.md). The
  native application guide is in [apps/campaign-native](../apps/campaign-native/README.md).
- [Development guide](development.md) and
  [headless development guide](headless-development.md) provide build, run,
  and verification commands.

## Product requirements

Use the feature documents for detailed behavior: [NPC presentation](npc-presentation-design.md),
[player presentation](player-presentation.md), [UI and workspace](ui-ux.md),
[data model](data-model.md), [sessions](sessions.md), [story threads](story-threads.md),
[items](items.md), [inventory](inventory.md), [locations](locations.md),
[factions](factions.md), [maps](maps.md), [map requirements](map-requirements.md),
and [image import](image-import.md). These documents may contain proposals or
historical designs; use the owner decision register to resolve conflicts.

## Evidence and release gates

The domain audits linked from the [native requirements audit](native-requirements-audit.md)
retain detailed checks and limitations. Individual `native-*-proof.md` reports
retain reproducible interaction evidence; historical failures remain labeled
as historical. See [Linux distribution](linux-native-distribution.md) and
[physical acceptance gates](native-physical-qualification.md) for packaging
and hardware status. [macOS engineering build preparation](native-macos-preparation.md)
records the separate unqualified later-platform workflow. [Puzzle runtime feasibility](puzzle-runtime-feasibility.md)
is research only; no runtime is approved.

## Historical context

[Headless acceptance map](headless-acceptance-map.md) preserves the earlier
headless implementation baseline and Phase B results. It is historical context,
not a current parity ledger. The [product readiness assessment](product-readiness/README.md)
and [workflow inventory](product-readiness/workflow-inventory.md) retain earlier
gap analysis and its provenance. The [full migration checklist through PR #1](history/migration-checklist-through-pr1.md)
preserves the superseded cumulative evidence log. [Brainstorm](brainstorm-doc.md),
[maps and locations design brief](maps-locations-design-brief.md), the
[archived tactical-map goal](history/tactical-map-goal.md), and the
[superseded Blood proposal](history/blood-rewrite-swarm.md) retain proposals and
completed-slice context; they do not supersede current requirements or decisions.
