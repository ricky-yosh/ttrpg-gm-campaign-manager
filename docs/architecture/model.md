# What is campaign truth?

[Architecture](README.md) · **Private by default.** The [model](../../pkg/model/edits.blood) uses stable record IDs. The [Records editor](../../pkg/gmforms/view.blood) and [ordinary CLI](../../cmd/campaign/README.md) submit guarded changes to one authority. Inverse lists, search results and screen state are projections.

| Stored input | Rule or derived view |
| --- | --- |
| NPC, faction, NPC affiliation edges | Unique NPC/faction pairs. Derive the roster only from edges classified as membership. No second writable roster. |
| Location, item, story thread, session prep, session note | Typed references connect people, places, possessions, open threads and sessions. Renames keep IDs. Validate both ends. |
| Map, optional immutable underlay, grid origin/scale, pins, token placement, fog cells | Bind pins to stable IDs, map and coordinates. Guard moves by geometry version. Commit [batched fog edits](map-edits.md) privately. Transient public motion uses [separate authority](live-play.md). Exclude hidden tokens and pins from [player frames](presenter.md#private-construction). |
| Encounter, participants, turn order, current turn, conditions | Reference NPCs and optional tokens. Store [private starting stats](statblocks.md) separately from current HP, initiative and conditions. Commit encounter changes atomically. |
| [Private puzzle setup](puzzles.md#private-play) | A `puzzlesetup` row binds a name, package ID, version, digest, preset, clue and answer to one local ID. It has no links or public fields. A missing package prevents launch but leaves the row valid. Game state stays in the helper. Saving a result creates a separate private session note. |
| Explicit public labels, descriptions and approved media candidates | Everything else defaults private. A link grants no visibility to its target. Public eligibility alone never publishes. |

Friendly, enemy and unclassified ties confer no membership. The [earlier affiliation tests](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/crates/campaign-core/src/campaign/faction_relationships.rs#L405-L419) show why a role label alone is ambiguous. Preserve that distinction on [import](migration.md#copy-validate-select).

Reject dangling links, cross-campaign IDs and implicit cascading deletion. Return affected references so the GM can unlink or replace in one guarded command. Keep view selection, follow preference and unsent drafts client-local. Keep presentation state private to the owner and puzzle execution ephemeral.

The [historical workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md) motivates linked work. The [Tauri commands](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/ttrpg-gm-cm-app/src-tauri/src/campaign/commands.rs) passed whole campaigns for save and NPC updates. Replacing a snapshot from a stale editor can discard unrelated work. Choose intent commands over whole-document replacement. Full event sourcing offers reconstruction but requires replaying every historical command interpretation. Current rows plus a transaction journal suffice for reopen and bounded catch-up.

### Check a link or offer an edit

[Linked-record previews](link-previews.md) project authorized saved values
from these same links. They create no stored summary. A
[record proposal](record-proposals.md) persists separately from current
records. Only acceptance runs a guarded record edit. Until then a proposal
cannot supply a name, link, roster member, preview or player input.

### Saved map artwork

[Q54](map-layers.md#draw-in-a-reproducible-order) adds a map-local ordered
tree and independent placements. [Q55](terrain.md#bound-the-work) adds
versioned terrain tile references. Store accepted edits through the owner.
Admit [transparent source versions](source-art.md) without changing opaque P6 identities. Apply [operation-specific rights](map-access.md) separately to layers, placements, tiles and sources. Keep each [copy independent](map-assets.md#originals-and-placed-copies).
Never fold the existing single fog raster per map or live markers into the
artwork tree. Saved GM visibility, field sharing in history and explicit
player eligibility are independent.

## Proposed editable map records

The [same owner](owner.md) stores the following in the bsqlite database alongside the live map records. The package holds media by digest. A map may start empty, with a flat image or with both artwork and structured parts.

| Record | Authority |
| --- | --- |
| [Asset version](map-assets.md) | Reusable definition, local part tree, internal anchors, media references and provenance. |
| Placed group and parts | Map-local root transform, stable part IDs, parent-relative poses and local edits. A reference to a campaign location grants no power to change it. |
| Site repair | A patch belongs to the plot and source image version. It stays when a group moves. |
| [Road run](map-roads.md) | Line, anchors, kit version, fitted pieces, protected edits and keep-clear areas. |
| Connections | Stable endpoint IDs, level, intended uses and current passage constraints. The door, hall and shared fork each keep their own identity. |

Version these records separately from map calibration. A road edit need not invalidate an unrelated token drag. Guard any placement constraint it actually changes. Search indexes and cached composites are derived. [Structural proposals](map-apply.md) and [player frames](presenter.md#editable-maps) are transient.

Next → [Map workflow](map-authoring.md) · [Atomic edits and undo](save.md) · [Guard checks](storage-checks.md#guarded-records)
