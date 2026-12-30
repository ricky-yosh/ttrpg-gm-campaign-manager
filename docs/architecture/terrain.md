# How does the GM paint a meadow?

[Q55](matrix.md#q55) · [Acceptance](map-art-checks.md#stroke-oracle) · **Accepted.** [Linux owner and receiver checks](../../PROGRESS/seam25.md) cover part of the [implementation](../../pkg/engine/terrain.blood). Visible painting remains open.

In [design 13](../design/README.md#d13)
the GM paints a meadow, then narrows the brush near the river at 6–9 seconds.
The 144 → 72 px change at 60% softness and panel layout are illustrative.

**Release commits one changed stroke.** Leave the underlay, [fog, tokens](map-edits.md),
pins, roads, passage and player output untouched. [Structural Apply](map-apply.md)
stays separate. [Tiled terrain sets](https://doc.mapeditor.org/en/stable/manual/terrain/)
can adjust neighbors to match connections. Here a stroke stops at its footprint.

## Before the stroke

- **Target.** Select one drawable terrain leaf in the [map tree](map-layers.md#choose-an-edit-target).
  The leaf and every ancestor must be visible to the GM and unlocked in saved
  state. Groups pass through. Name the target and any block. Never switch silently.
- **Texture.** Pick an [admitted source](source-art.md). Preview its repeat
  with transparency intact. Pin the campaign version, dimensions, format,
  digest, origin and use restrictions.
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
down to 1/256 px. Consume each sample once in acquisition order, including
coalesced samples and release. Drop consecutive equal points after quantizing.
Never substitute frame endpoints for the intervening path. Join samples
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
Anchor at map zero across tiles and strokes. Sample straight linear
RGB `T` with alpha `t` at `(x mod width, y mod height)` using texture
dimensions. Opaque P6 has `t = 1`. For premultiplied leaf RGBA `P` at
press use [Porter–Duff compositing](https://www.w3.org/TR/compositing-1/).

| Operation | New premultiplied sample | Effect |
| --- | --- | --- |
| Paint · source-over | `b × (T,1) + (1−b) × P`, where `b = a × t` | A transparent texel contributes nothing. |
| Erase · destination-out | `(1−a) × P` | Reveal lower layers without touching them. |

Quantize coverage and decoded straight color to integers in 0–65535,
nearest with ties up. Expand alpha bytes by 257. Compute effective Paint
coverage by multiplying quantized coverage by expanded alpha and rounding
after division by 65535. For each result channel evaluate the weighted sum
in wide integers and round once after dividing by 65535. Use the same
rounding throughout. Zero alpha requires zero RGB. Follow the [same conversions](map-layers.md#draw-in-a-reproducible-order) in preview, commit
and reopen. Check [partial alpha](source-art.md#transparent-import-checks)
separately from the opaque example below.

<details>
<summary>How to settle a rounding tie</summary>

Keep squared distance to the closest point as a rational. Clamp the projection
to the segment, handling a dab separately. For levels k = 1…65535 the exact
threshold is `outer − (k − 0.5) × (outer − inner) / 65535`. Use the largest
k whose squared threshold is at least the squared distance, or zero if none.
This comparison gives the reference result even on a half-step. Use checked
or widened intermediates. Compare optimized paths against this rule across
architectures, including distances immediately on either side of a tie.

</details>

**Tile edge.** Brush `(125.5,10)` to `(131.5,10)` at diameter 4, 50% softness
with a 3 × 1 texture of red, green, blue.
Columns 126–129 sample red, green, blue, red. Coverage in rows 7–12 is
`[0,32768,65535,65535,32768,0]` in each column. Over opaque blue at
`(126,8)`, Paint gives `(32768,0,32767,65535)`. Erase from that original
blue gives `(0,0,32767,32767)`.

## Bound the work

Use sparse 128 × 128 tiles anchored at map zero. Clip edge tiles.
[GEGL's aligned copies](https://developer.gimp.org/api/gegl/method.Buffer.copy.html)
illustrate how unchanged tiles can share storage. Replace only references
whose bytes or restrictions changed. This bounds writes for small
corrections and permits exact reversal across renderer updates.

Keep only guarded references in rows, snapshots and journal changes. Bind map,
leaf, tile coordinates, extent, digest and contributing texture versions.
Tombstone empty tiles. Never-painted and cleared areas are transparent.
Store a conservative set of contributing texture **versions** per tile.
Union a source only when it changes samples. Partial erasure or overpainting
cannot remove prior restrictions. Reset the set only on fully clearing that
tile. Bound the set with the row and reversal budgets. Save the exact set
on both sides of the change. Recheck it after Undo, Redo and reopen.

Store immutable tiles as private package media. Use premultiplied linear
RGBA16 in row order, high byte first, at most 128 KiB of samples per tile.
Prefix the samples with the eight ASCII bytes `CGMTILE1` and one unsigned byte
each for width and height. Hash the header and samples together. Verify both
dimensions against the clipped tile and reject any channel above alpha.
Keep tiles out of P6 import, ordinary media reads, exports and player delivery. A fully
painted 4096 × 2048 leaf uses 512 references and up to 64 MiB of tile data.
Require the reference snapshot to fit the [two-page watch limit](sync.md#large-replies)
on [reopen](migration.md#format-and-compatibility).
Quarantine on missing or corrupt required tiles. [Retain](history.md#old-map-images)
tiles and textures for current rows, journal groups, reversals, presentation,
backup and in-flight work.

**Trial limits.** Use integer diameters 1–512 px and whole percentages 0–100%.
Cap each stroke at 4,096 points, 48 distinct tiles and 67,108,864 pixel visits.
Before rasterizing, expand each segment box by the outer radius and clip to
map bounds. Count pixel centers including repeats and centers on the box
boundary. Count distinct tiles containing these centers. A dab has one box.
Use the [canvas and memory bounds](map-layers.md#trial-capacity). Redraw
dirty regions with neighboring samples. Process preview work incrementally,
coalescing redraws while retaining every path sample. Cancel excess work
with a visible reason. Limit pending work to one stroke per editor. Run
expensive raster work on bounded immutable inputs outside the owner queue.
Revalidate on return. Keep control renewals and safety stops responsive.

On [matched Macs](../research/live-map-benchmark.md#matched-trials), trace
120 evenly spaced samples in one second from `(512,1024)` to `(1536,1024)` on
4096 × 2048 art at 144 px and 60%. Include both endpoints. With input x
`floor(256 × (512 + i × 1024/119)) / 256` for i = 0…119, expect 2,668,880
pixel-center visits before distance tests across 20 distinct tiles.
Trial p95 ≤33 ms from input to preview and
≤100 ms from release to receipt and committed GM pixels. Record peak memory,
bytes, tiles, missed frames and lease behavior. For cost-limit and retraced
paths, report worst-case latency and cancellation separately. A pass on the
typical path gives no credit for those cases. Timing remains unqualified.

## Commit or cancel

Keep previews out of Save, Stage, Activity and owner traffic. Cancel on Escape,
loss of capture, focus or connection, leaving the map, changed settings,
tool, transform or target, invalid release or no net pixel change. Submit once.
The GM data client and authorized ordinary CLI share [target checks](map-layers.md#guard-each-change)
and [scoped operations](map-access.md) for Paint, Erase and each reversal.
Require media write even when reusing installed bytes. Accept bounded
paths, never caller-supplied tile replacements.

Use `terrain.paint` and `terrain.erase` with the guarded [stroke](../../pkg/maps/terrain.blood).
Pass ordered point coordinates as unsigned counts of 1/256 px, with an immutable
source ID for Paint and no source for Erase. The owner admits one background
stroke at a time. Retry an `owner.busy` refusal with the same request and key.
The bound GM data session fetches one private tile with `terrain.tile`, using
the map and leaf IDs, zero-based tile indices and the exact tile version.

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
   Installed orphans follow [confirmed collection](history.md#old-map-images).
3. Keep one complete [session reversal](history.md). Confirm Undo and Redo
   against the exact target and guards. Restore recorded references as fresh
   commits without resampling or overwriting unrelated work.
4. Recheck access on every bounded tile fetch by authorized map, leaf,
   coordinate and version. A digest alone grants no access. Verify extent,
   length, digest and samples. Install each [group](sync.md#subscribe-without-a-gap)
   atomically on its matching base. Bind cached regions to the installed
   versions. Until every changed visible tile is ready, keep the previous
   coherent view marked stale or block that region and its hit targets.
   Resync on gaps. Preserve drafts, input and camera. Suspend
   dependent writes on lost replies and reconcile by receipt in the same epoch.
   On unknown storage outcomes [recover exclusively](save.md#failure-semantics) with sidecars intact.

## Player boundary

Require [explicit eligibility](map-layers.md#keep-player-output-separate)
for the exact saved leaf and every retained contributing texture version
independently of GM visibility. Exclude private leaves before composition.
Refuse public use of the entire leaf if any contributing source is private
or uncertain. Keep private markings on a separate leaf or fully erase
affected tiles and repaint from permitted sources. Require fresh clearance
for changed content. Keep exposed ground opaque until eligible. Apply
opaque fog and [raster limits](../../pkg/artwork/raster.blood).
Recheck versions, order, coverage and eligibility on [Publish or Resume](presenter.md#serialized-transitions).
Send only reviewed flattened pixels. Changed dependencies invalidate Next.
Painting never supplies new Live content. Cancel any affected active gesture [safely](live-delivery.md#cancel-fence-or-stop). [Live Play](live-play.md) uses only pinned
approved material. [Safety stops](presenter.md#idle-and-reconnect) override Pause.
Keep paths, strokes, textures and previews out of [diagnostics](diagnostics.md).
