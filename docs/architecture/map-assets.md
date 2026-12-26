# What travels with the inn?

[Map workflow](map-authoring.md) · **Independent copies are required.** The detailed building, site repair and interchange workflows remain proposed.

## Originals and placed copies

**Accepted ownership rule.** Each use has a campaign-local identity and
independent editable state. The [layer](map-layers.md) and [paint](terrain.md)
contracts apply this rule to image placements and texture use. Deduplicate
[canonical source bytes](source-art.md) by digest within a campaign. Check
[access](map-access.md) separately for every use. Never share a mutable record,
permission, history or live path back to a library or another campaign.
Reimport or repair creates a new version. Adopting it elsewhere requires
a separate explicit change to that copy. Keep prior versions while needed.
Verify [same-map and cross-campaign isolation](map-art-checks.md#watermill-fixture).

### Proposed building workflow

On a blank map, draw walls, a door, steps and a roof. Group them, mark the entrance and attach the steps to the door. The GM can save that group for reuse or keep it unique.

The campaign owns immutable, versioned definitions for adopted buildings, parts and road samples. The local catalog indexes available sources. A definition lists its parts, local transforms, attachment points, internal links, media digests and provenance. Record origin, reuse restrictions and uncertainty. Admit only the material selected for use. Keep [required bytes](history.md#old-map-images) in the package.

On placement allocate new group and part IDs, remap internal links and retain the source version. Share immutable media by digest. Edit the copy freely. Saving a variant creates a new definition from explicitly selected reusable parts. Exclude occupants, site links, encounters, private clues, visit history and fog. An additional drawing of the **same** inn can link to its existing campaign location. Placing another inn creates no such association.

| Action | What follows | What stays independent |
| --- | --- | --- |
| Drag the group | One parent transform carries roof, walls, door, windows and attached steps. | Street, well, ground repair, loose marks and tokens. Recheck the drive. |
| Open the group | Move a window, lift the roof or slide the door. Close the old opening and carry its steps. Preserve the door ID and link to the same hall. | The original and other copies. Expose only the actual underlying surface or an explicit gap. |
| Remove an entrance | List affected paths and the interior link. Offer a new door, an explicit dead end or removal of an unused branch. | Shared paving and the shop's branch. An unresolved end grants no passage or view. |

Each part has at most one parent. Reject cycles. Moving a door or the whole inn moves the entrance anchor at the outer step. Preview a refit from there to the first shared fork or fixed curb. Preserve the far endpoint and other users. Show a blocked approach or broken join for [GM review](map-apply.md) if no fit works. Neither proximity nor overlapping paint creates access.

Rotation and mirroring are explicit choices. A label can move alone. Correcting the drawing leaves the business, testimony, exploration and NPCs alone. Flag linked clues privately for review.

## Start with a flat map

1. Keep the admitted original private, immutable and locked as an underlay. Calibrate only what is known. A clean tracing can serve tonight. A painted roof remains a decoration until the GM adds structure.
2. Trace or isolate the building over the image. Include a patch for its painted footprint in the same [placement and Undo](history.md#structural-map-edits). Anchor the patch to that image and position so it stays through later moves. Inspect edges, shadows and lettering at both sites. Guessed ground stays private.
3. Add parts and mark one real entrance when useful. Confirm any imported wall, door or level against the drawing. Recheck registration and patch coverage on image replacement. Never infer an interior, traversal or publication rights from pixels.

A raster preserves appearance. Layered artwork can retain separable paint. [Tiled JSON](https://doc.mapeditor.org/en/latest/reference/json-map-format/) can describe objects and layers. An importer would still need bounded decoding, explicit mapping and [copy and reopen checks](migration.md) for scale, links and losses. Assume no importer or ready-made source library. Adopted media uses the [new package layout](migration.md#format-and-compatibility).

Next → [Find or adapt](map-tools.md) · [Road connections](map-roads.md) · [Ownership checks](map-authoring-checks.md#parts-and-roads)
