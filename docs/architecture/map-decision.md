# What should remain editable after the first move?

[Map workflow](map-authoring.md) · **Structural design proposed, unverified.** The direction is authoring in one Map tab. [Map layers](map-layers.md), [terrain painting](terrain.md) and [independent copies](map-assets.md#originals-and-placed-copies) are accepted separately. The structural representation, delegation and supporting tools remain proposals.

## Starting point

Preserve [live token and fog edits](map-edits.md), the [single Blood owner](owner.md), native bsqlite storage, JSON-RPC, bounded session history and [explicit publication](presenter.md). Follow the [delivery order](milestones.md#map-authoring) from the owner and CLIs to the GM window.

*Move the inn twice* asks which things travel and what stays at the site. *Draw the road once in Map Think Tank* asks which choices survive a refit. Both are paper explorations. Even a familiar pawn still needs explicit publication.

<details>
<summary>Original design baseline</summary>

The paper comparison used local `audit/gm-docs-current` at `f2aaf1f`.
It combined the flat images and overlays on [main at `c84afaf`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/commit/c84afaf447efe0c9dee1018a885570f8115ab382)
with local RPC, gesture and safety work. See the [current authoring rows](matrix.md#map-authoring) for the beta implementation and outstanding checks.

</details>

## Compare the options

| Approach | Useful for | Cost on the second edit |
| --- | --- | --- |
| Flat artwork and independent stamps | Fast tracing, cleanup and one-off alleys. [Krita](https://docs.krita.org/en/tutorials/saving-for-the-web.html) distinguishes layered work from a flattened export. | Painted stairs, doorways and access have no separate identity. The GM repairs each join again. |
| Linked templates and terrain tiles | Consistent kit updates. [Tiled](https://doc.mapeditor.org/en/latest/manual/using-templates/) propagates changes except overridden properties. | Later edits can change many inns. [Edge and corner sets](https://doc.mapeditor.org/en/latest/manual/terrain/) need many variants and favor a grid. |
| Regenerate the district from routes or rules | Rapid broad revisions. [Procedural architecture research](https://www.cg.tuwien.ac.at/research/publications/2008/LIPP-2008-IEV/) shows why persistent exceptions matter. | A small bend can disturb distant work. Reopen and Undo depend on reproducing old generation exactly. |
| Independent editable copies and bounded path refits over optional flat art | Keep authored parts, replace a short run and review the affected connections. | More records, explicit anchors and versioned kit preparation. Fixes to an original need deliberate reuse. |

**Recommend bounded refits with independent copies.** Store [accepted parts and links](model.md) and [fitted placements](map-roads.md) in the campaign. Keep the drawing and its editable inputs. A reopened street remains usable without a library, model or generator. Reconsider the fit strategy if the [second move or refit](map-authoring-checks.md) loses hand work, leaks a clue or costs more GM effort than the manual baseline. Implicit template propagation is excluded.

## Decisions for the GM

- **First authoring priority.** Try a finished sample with explicit repeat choices first. Should measured cart clearance or automatic route planning take priority over visual drafting?
- **Delegation.** Require GM Apply for each structural change initially. Should a GM later be able to delegate a bounded class of routine refits?
- **Missing art.** Keep creation local and manual initially. Should an explicitly selected roof brief or style crop ever be allowed to leave the Mac?

No generation model, interchange format, rendering library or Psychoscript dependency is selected. [Format trials](map-assets.md#start-with-a-flat-map) need representative synthetic inputs before promising compatibility.

Next → [Asset ownership](map-assets.md) · [Agent tools](map-tools.md) · [Apply and Undo](map-apply.md) · [Matrix](matrix.md#map-authoring)
