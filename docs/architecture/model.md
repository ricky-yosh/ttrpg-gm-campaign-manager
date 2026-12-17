# What is campaign truth?

[Architecture](README.md) · **Private by default, runtime pending.** Keep one authoritative model. The proposed records use stable opaque IDs. Treat inverse lists, search results and screen state as projections.

| Stored input | Rule or derived view |
| --- | --- |
| NPC, faction, NPC affiliation edges | Unique NPC/faction pairs. Query edges for faction membership. No second writable roster. |
| Location, item, story thread, session prep, session note | Typed references connect people, places, possessions, open threads and sessions. Renames keep IDs. Validate both ends. |
| Map, immutable image digest, grid origin/scale, pins, token placement, fog cells | Bind each pin to its stable ID, map and coordinates. Validate moves against that map’s geometry version. Hidden tokens and pins are private. Apply [batched fog edits](map-edits.md) privately and [flatten only approved content](presenter.md#private-construction) for players. |
| Encounter, participants, turn order, current turn, conditions | Reference actors and optional tokens. Advance turn and update conditions atomically. Keep GM statistics private. |
| Explicit public labels, descriptions and approved media candidates | Everything else defaults private. A link grants no visibility to its target. Public eligibility alone never publishes. |

Reject dangling links, cross-campaign IDs and implicit cascading deletion. Return affected references so the GM can unlink or replace in one guarded command. Keep view selection, follow preference and drafts client-local. Keep presentation state private to the owner and puzzle execution ephemeral.

The [historical workflow inventory](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/product-readiness/README.md) motivates linked work. The [Tauri commands](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/ttrpg-gm-cm-app/src-tauri/src/campaign/commands.rs) passed whole campaigns for save and NPC updates. Replacing a snapshot from a stale editor can discard unrelated work. Choose intent commands over whole-document replacement. Full event sourcing offers reconstruction but requires replaying every historical command interpretation. Current rows plus a transaction journal suffice for reopen and bounded catch-up.

Next → [Map gestures](map-edits.md) · [Atomic edits and undo](save.md) · [Guard checks](storage-checks.md#guarded-records)
