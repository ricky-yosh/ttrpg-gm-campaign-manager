# How does an agent find or make just the missing piece?

[Map workflow](map-authoring.md) · **Proposed tools, unverified.** Give the GM and agent the same bounded [catalog](rpc.md#catalog-boundaries) and owner validation. Keep selection, comparison and placement in one Map tab. Method names below are illustrative.

## Describe the selected site

Apply [separate map scopes](map-access.md). The GM selects a plot and the permitted examples. `map.site` returns a versioned brief for that selection. Resolve opaque references inside the authenticated campaign and epoch. Here is a synthetic request for an editable stone inn.

| Typed field | Example |
| --- | --- |
| Site and map references, geometry version string | Plot 7 on Mill Lane, map `m1`, version `"12"` |
| View enum, orientation, scale with units or unknown | Top down, north up, 8 pixels per metre |
| Footprint polygon in map units, excluded areas | 12 × 8 m plot. Avoid the well and preserve the loading bay. |
| Part list, access endpoint, facing and level | Liftable roof, door and attached steps. Face the selected Mill Lane curb at ground level. |
| Style reference list | Two GM-selected clean crops of nearby slate and cobbles, with palette and light direction |

Return permitted fields only. No whole-map screenshot, unrestricted folder listing, notes, unrelated tokens or concealed geometry. Keep hidden constraints inside owner validation. Use an opaque review-needed result for conflicts outside the caller's scope. Recheck access on each request. Without a proven [caller binding](audit.md#filter-before-paging), deny restricted access. This cannot contain hostile processes running as the GM.

## Find → adapt → make

1. **Find.** `assets.find` searches only collections the GM made available. Return bounded candidates with type, version, provenance, permitted use and fit limitations. Rank needed editability, entrance, scale and footprint before appearance. Offer a beautiful flat inn as decoration. An empty catalog is a valid result.
2. **Adapt.** `map.propose` can fit an editable house, change the door and try an existing roof on the [placed copy](map-assets.md). Show the ground footprint separately from roof overhang and shadows. Compare at actual map scale with adjacent walls and the path.
3. **Make only the gap.** If slate is missing, derive a roof-only brief with dimensions, attachment, view and approved style. Draw it locally, import a selected piece or keep a placeholder. Before any future generation, require a search and adaptation review, GM consent to the exact request and an approved tool. No automatic network access. Validate returned bounds, mounting points, provenance and actual editable parts like any import. Reject unsafe references and active content. Never auto-place.

For a road, send the same tool a reroute intent with the site, run ID, A and B anchors, proposed line, kit version and protected exceptions. The owner discovers affected users itself. Only [reviewed Apply](map-apply.md) commits a structural proposal. Search results and private examples confer no right to publish. Keep crops, tool inputs and responses out of [support reports](diagnostics.md).

[Inkarnate's catalog](https://help.inkarnate.com/en/articles/5242141-catalog) illustrates search by pack and tag. [Editable groups](https://help.inkarnate.com/articles/2367372-groups) illustrate a separate capability worth checking in place.

Next → [Agent and GUI checks](map-authoring-checks.md#tools-and-the-open-window) · [Open decisions](map-decision.md#decisions-for-the-gm)
