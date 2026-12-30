# Where do creature statistics live?

[Model](model.md) · [Q05](matrix.md#q05) · [Prep a scene](../beta.md#prep-a-scene)

**Keep a reusable creature on its NPC and current combat state on each encounter participant.** Characters, allies and enemies can all use the same optional private section. No extra tab, bestiary or rules engine is required.

## One tagged field set

The [original dossier](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/aea101dcb5b5e70ed9fd995b0f7d248b47842403/docs/npc-presentation-design.md#statblock-direction) and [field-set notes](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/aea101dcb5b5e70ed9fd995b0f7d248b47842403/docs/data-model.md#statblock-field-sets) define the layout and data separation. The [current model](../../pkg/model/statblock.blood) bundles one D&D 5.5e / 2024 definition. Its `fieldSet` is `dnd-2024` and `version` is 1. The owner validates the tag, ordered field definitions and named feature groups. Unsupported data fails validation without conversion. An absent statblock stays absent.

The NPC name supplies identity. The definition owns size, type, alignment, AC, HP, movement, initiative, abilities, saves, skills, defenses, senses, languages, challenge and proficiency. Named features can repeat within Traits, Actions, Bonus actions, Reactions and Legendary actions. Descriptions retain paragraph breaks. The GM supplies the numbers and prose. The app calculates no bonuses, damage or challenge.

## Edit in context

Use the [inline editor](../../pkg/gmforms/stat_view.blood). For an NPC without stats, show Add statblock before long notes in both Read and Edit. A wide dossier places private notes beside the statblock and links. A narrow one stacks the stats above public fields. Empty groups disappear in Read. Cancel discards only the statblock changes. Save commits the record together, guarded by its version and dependencies. Build the field map in [wire order](../../pkg/gmforms/stat_commit_tests.blood) so an exact Save receipt can close the editor. A reply cannot overwrite later typing. Parked drafts survive navigation and stale edits require [comparison](sync.md#protect-the-draft).

## Run two of the same creature

When adding a [participant](../../pkg/gmforms/encounter.blood), copy any saved template once. Seed independent current HP and initiative from that copy. Unsaved NPC values never seed an encounter. Preserve existing free-form GM statistics. Each instance keeps its own token, conditions, position in order and current values. A later template change cannot rewrite the starting copy. The current turn shows that copy. Following the NPC link opens the reusable record.

Each [statblock](../../pkg/model/statblock.blood) can contain up to 128 KiB of encoded JSON. Starting copies count toward the [1 MiB request limit](../../pkg/wire/canonical.blood) along with every other row, guard and the RPC envelope. The [form](../../pkg/gmforms/stat_budget_tests.blood) flags an oversized encounter and keeps the draft editable. It rejects groups whose bodies alone exceed the limit. The wire checks the full request. Preserve every copy on rejection.

A selected saved Map token can [open its NPC](../../pkg/gmmap/inspect_tests.blood) after the editor, map, token and target are rechecked. Private inspection cannot interrupt a Live gesture. No statblock is eligible for a shared field or player payload. Adding private stats or a repeat ID removes participant sharing from that draft. The owner rejects attempts to share the combined field. [Portraits](npc-projection.md) still start image-only.

Verify [J1-G.4](journeys.md#j1-mac-editing), [owner persistence and privacy](../../pkg/engine/statblock_tests.blood), [independent instances](../../pkg/gmforms/encounter_tests.blood), and [mounted Save and restart](../../tests/native/README.md#private-editing-on-linux).
