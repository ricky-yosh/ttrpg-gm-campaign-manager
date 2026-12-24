# How does the GM paint a meadow?

[Matrix](matrix.md) · **Q55 accepted, unverified.** In [design 13](../design/README.md#d13)
the GM paints a meadow, then narrows the brush near the river at 6–9 seconds.
The 144 → 72 px change at 60% softness and panel layout are illustrative.

**Release commits one changed stroke.** Leave the underlay, [fog, tokens](map-edits.md),
pins, roads, passage and player output untouched. [Structural Apply](map-apply.md)
stays separate. [Tiled terrain sets](https://doc.mapeditor.org/en/stable/manual/terrain/)
can adjust neighbors to match connections. Here a stroke stops at its footprint.

## Before the stroke

- **Target.** Select one drawable terrain leaf in Q54's ordered map tree.
  The leaf and every ancestor must be visible to the GM and unlocked in saved
  state. Groups pass through. Name the target and any block. Never switch silently.
- **Texture.** Pick a named [admitted RGB8 P6 image](../../cmd/campaign/README.md#attach-artwork-to-a-new-map).
  Preview its repeat including PNG transparency flattened onto white. Pin
  the campaign version, dimensions, digest, origin and use restrictions.
  Reject missing or corrupt textures. Erase needs no selected texture.
- **Ownership.** Keep immutable bytes in each package. Replacements create
  versions for future strokes. Give copies independent IDs and permissions.
  Edits never propagate to the source or another copy, even across campaigns.
- **Brush.** [Inkarnate](https://help.inkarnate.com/en/articles/4018103-brush-tool)
  separates size, softness and active-layer erase. Show Paint or Erase,
  diameter in map pixels and edge softness as a percentage. Preview the
  clipped circular footprint, core and result privately. Keep choices local.

Give VoiceOver labels, values, bounds, focus, selection, coordinates, blocked
reasons and save status. Use high-contrast static outlines and text. With Map
focused, support numeric entry and keyboard selection, one-pixel cursor steps,
start, finish and cancel. Allow [points without dragging](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html)
with explicit finish.

## One footprint at every zoom

Freeze target, guards, transform, mode, texture and brush settings at press.
Invert the camera to map pixels measured right and down from the top left.
Require finite points inside `[0,width) × [0,height)`. Round coordinates
down to 1/256 px. Join ordered samples including coalesced events and release
by straight segments with round ends. Treat a click as one dab. Clip at the
map edge. Pressure, dwell, grid and display scale never modify coverage.

**Coverage.** For pixel `(x,y)` take the shortest Euclidean distance `d` from
`(x+0.5,y+0.5)` to the path. For radius `r = diameter / 2` and softness
fraction `s`, set `inner = max(0, r × (1−s) − 0.5)` and `outer = r + 0.5`.
Coverage `a = clamp((outer−d)/(outer−inner), 0, 1)` includes a one-pixel
transition at zero softness. Use exact distance until rounding. Following
[Krita's Wash](https://docs.krita.org/en/reference_manual/brushes/brush_settings/opacity_and_flow.html),
apply coverage once per stroke. Only a new stroke builds on that paint.

**Paint or erase.** Repeat [as in GIMP](https://docs.gimp.org/3.0/en/gimp-tool-clone.html).
Anchor at map zero across tiles and strokes. Take opaque color `T` at
`(x mod width, y mod height)` using texture dimensions.
Decode [sRGB](https://www.w3.org/TR/css-color-4/) to linear light. For
premultiplied leaf RGBA `P` at press, use [Porter–Duff compositing](https://www.w3.org/TR/compositing-1/).

| Operation | New premultiplied sample | Effect |
| --- | --- | --- |
| Paint · source-over | `a × (T,1) + (1−a) × P` | Full coverage replaces the pixel. |
| Erase · destination-out | `(1−a) × P` | Reveal lower layers without touching them. |

Round coverage, decoded color and each output channel to the nearest multiple
of 1/65535, ties up. Round once per complete expression. Zero alpha requires
zero RGB. Use Q54's bottom-to-top source-over order. Preview and owner must agree.

**Tile edge.** Brush `(125.5,10)` to `(131.5,10)` at diameter 4, 50% softness
with a 3 × 1 texture of red, green, blue.
Columns 126–129 sample red, green, blue, red. Coverage in rows 7–12 is
`[0,32768,65535,65535,32768,0]` in each column. Over opaque blue at
`(126,8)`, Paint gives `(32768,0,32767,65535)`. Erase from that original
blue gives `(0,0,32767,32767)`.

## Bound the work

Use sparse 128 × 128 tiles anchored at map zero. Clip edge tiles. Keep only
guarded references in campaign rows, snapshots and journal changes. Bind map,
leaf, tile coordinates, extent, digest and contributing texture versions.
Tombstone empty tiles. Never-painted and cleared areas are transparent.

Store immutable tiles as private package media. Use premultiplied linear
RGBA16 in row order, high byte first, at most 128 KiB per tile. Keep them
out of P6 import, ordinary media reads, exports and player delivery. A fully
painted 4096 × 2048 leaf uses 512 references and up to 64 MiB of tile data.
Require [reopen](migration.md#format-and-compatibility) within the two-page watch limit.
Quarantine on missing or corrupt required tiles. [Retain](history.md#old-map-images)
tiles and textures for current rows, journal groups, reversals, presentation,
backup and in-flight work.

**Trial limits.** Use integer diameters 1–512 px and softness 0–100%.
Cap each stroke at 4,096 points, 48 distinct tiles and 67,108,864 pixel visits.
Before rasterizing, expand each segment box by the outer radius and clip to
map bounds. Count pixel centers including repeats. A dab has one box.
Bound queues and caches independently of [map area](../../pkg/maps/records.blood).
Redraw dirty regions with neighboring samples. Protect renewals and safety stops.

On [matched Macs](../research/live-map-benchmark.md#matched-trials), trace
120 evenly spaced samples in one second from `(512,1024)` to `(1536,1024)` on
4096 × 2048 art at 144 px and 60%. Trial p95 ≤33 ms from input to preview and
≤100 ms from release to receipt and committed GM pixels. Record peak memory,
bytes, tiles, missed frames and lease behavior. Timing remains unqualified.

## Commit or cancel

Keep previews out of Save, Stage, Activity and owner traffic. Cancel on Escape,
loss of capture, focus or connection, leaving the map, changed settings,
tool, transform or target, invalid release or no net pixel change. Submit once
via [trusted GM control](rpc.md#trusted-gm-calls). Deny ordinary CLI discovery
and execution of paint, erase and their reversals. Block generic write bypasses.

1. The [owner](owner.md) checks authority and [receipts](save.md#commit-protocol)
   before versions. Return the original result only for exact retries.
   Guard map, geometry, leaf ID and kind, ancestry, order, membership, visibility,
   locks, texture and leaf content including tile absence. Later strokes on
   this leaf conflict. Recompute from the path. Reject stale or empty edits.
2. Check arithmetic, [wire](../../pkg/wire/canonical.blood), media, journal,
   full inverse, receipt and [post-edit snapshot](sync.md#large-replies) limits before
   writing. Explain refusals. Never truncate, split or downsample a stroke.
   Verify and durably install changed tiles first. In one bsqlite transaction
   commit references, versions, one revision, a private journal group with
   both states and access rules, and the receipt. Rollback exposes no change.
3. Keep one complete [session reversal](history.md). Confirm Undo and Redo
   against the exact target and guards. Restore recorded references as fresh
   commits without resampling or overwriting unrelated work.
4. Recheck access on every bounded tile fetch. Verify digest, extent and
   samples. Install each [group](sync.md#subscribe-without-a-gap) atomically on its
   matching base. Resync on gaps. Preserve drafts, input and camera. Suspend
   dependent writes on lost replies and reconcile by receipt in the same epoch.
   On unknown storage outcomes [recover exclusively](save.md#failure-semantics) with sidecars intact.

## Player boundary

Require explicit eligibility for the exact saved leaf and contributing
textures independently of GM visibility. Exclude private leaves before
composition. Reject any leaf mixing permitted and private paint. Keep exposed
ground opaque until eligible. Apply opaque fog and [raster limits](../../pkg/artwork/raster.blood).
Recheck versions, order, coverage and eligibility on [Publish or Resume](presenter.md#serialized-transitions).
Send only reviewed flattened pixels. Changed dependencies invalidate Next.
Live stays fixed until approved delivery or a [safety stop](presenter.md#idle-and-reconnect).
Keep paths, strokes, textures and previews out of [diagnostics](diagnostics.md).
