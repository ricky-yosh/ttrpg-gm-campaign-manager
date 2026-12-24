# What changes when the GM hides Watermill?

[Q54](matrix.md#q54) · [Design 12](../design/README.md#d12) · [Acceptance](map-art-checks.md#watermill-fixture) · **Accepted, implementation and verification pending.**

Move Watermill below Roads. Where the drawings overlap, the road now covers
the mill. Hide Watermill to inspect the river, show it again, then lock it.
Try to drag the mill. The editor identifies the lock and leaves both drawings
in place. Players see the same approved frame throughout.

The still selects Buildings. The clip shows Watermill below Roads at 0:03,
hidden at 0:05 and locked at 0:08. Labels and panel placement are illustrative.
The beta [GM canvas](../../pkg/gmmap/paint.blood) and
[public renderer](../../pkg/artwork/projection.blood) use fixed drawing passes.

## Build a stack

On a blank map or above a fixed underlay, create an artwork layer, terrain
layer or group. Preview insertion above or below a sibling or inside a group.
Default to the top of the root with no selection. New rows start private,
shown and unlocked subject to parent settings. Select the row after success.

| GM action | Result |
| --- | --- |
| Name or rename | Offer a numbered default. Require a single line with visible text. Reject controls and overlong input without truncation. Distinguish repeated names by path and position. Renaming preserves IDs. |
| Add artwork | Choose an [image already admitted to this campaign](../../cmd/campaign/README.md#attach-artwork-to-a-new-map). Preview its stored pixels at native size. The current import flattens PNG transparency onto white. Confirm the top-left map pixel with the whole image in bounds. |
| Reuse a drawing | Place each copy at the front of its layer with a fresh ID. Share only immutable bytes by digest. Move one copy on the map or transfer it to the front of another artwork layer without changing its source or siblings. |
| Organize | Group stalls to hide the market at once. Move contiguous siblings into a new group in place or move a row to a chosen position. Moving a group preserves IDs, internal order, child settings and map coordinates. Move its children out to empty it. |
| Remove | Confirm detaching a selected image. Erase paint through the terrain tool. Remove only empty, unreferenced rows. List blocking contents or dependencies. Never cascade or collect media. |

No catalog, interchange format or transform tools are required.
[Terrain](terrain.md) has its own stroke rules.
For [proposed structures](map-assets.md), assign, reassign or remove the whole
drawing through a [reviewed plan](map-apply.md). Keep repairs at the original
site below authored artwork. Reordering cannot refit roads or change access.
Despite the pictured Pins row, [pin, token and fog tools](map-edits.md)
retain their separate guards, edit paths and overlay order.

## Choose an edit target

Save each row's GM visibility and lock. Visibility requires **every** row on
the path to be shown. **Any** lock along the path blocks edits. Show the
controlling group. Parent changes preserve child settings. Allow visibility
changes on locked rows. Unlock at the source.

- **Inspect.** Select any row, including a group or a hidden row. Keep selection,
  expansion, scroll, tool and camera local to the window. Collapse never hides
  artwork. Clear a lost target without choosing a replacement.
- **Edit.** Target one visible, unlocked artwork or terrain layer compatible
  with the tool. Pick drawings front to back on that selected layer only.
  Explain a blocked gesture without falling through to another drawing.
  Require both layers to be editable for a transfer.
- **Organize.** A lock blocks moving, renaming or removing that row and editing
  its contents. Block insertion into locked groups and moves carrying a
  locked descendant. An unlocked sibling can pass a locked row, as Watermill
  passes Roads. Hidden rows can still be organized.
- **Use the keyboard.** Provide named actions for every operation, including
  choosing a destination without dragging. Expose hierarchy, order, selection,
  effective states and errors to VoiceOver. Keep focus on the moved row.
  Give persistent feedback independent of color, hover or animation.

Preview drags locally. Submit once per valid drop, confirmation or toggle.
Cancel before submission on Escape, a lost target, tool or map change, lost
focus, lost capture or disconnection. Skip unchanged edits. Distinguish
pending work from committed changes. Save and Stage exclude previews.

## Draw in a reproducible order

Store one tree per map. Each row has a stable ID and one parent, root or group.
Record sibling and placement order. Reject cycles, duplicate membership,
dangling references, incompatible kinds and cross-map moves. List the front
row first. Draw back to front, finishing each subtree in place. Groups pass
children through without painting, clipping or transforming them.

The original underlay, when present, stays fixed underneath the tree. On a
blank map use a neutral opaque base. Draw eligible site repairs before the
leaves. Draw the separate fog, grid, pin, token and tool passes afterwards.
The GM may inspect hidden game pieces privately. The [public renderer](presenter.md#private-construction)
uses its own safe base and clips visible markers to revealed pixels.
An excluded scan can never become the backdrop for transparent paint.

Composite visible leaves bottom to top using normal
[source-over (§9.1.4)](https://www.w3.org/TR/compositing-1/).
Use premultiplied linear sRGB with 16-bit RGBA channels. For each channel,
including alpha, compute `S + round(D × (65535 − A) / 65535)` using wide
integers, front sample S with alpha A and accumulated sample D. Round to
nearest, ties up. Fully transparent pixels contribute nothing. Use the same
[sRGB transfer functions](https://www.w3.org/TR/css-color-4/#color-conversion-code)
and rounding for input and final RGB8 encoding. Pin conversion tables and
compare all entries with an independent high-precision reference on both
targets. Cache arrival order, tile boundaries and zoom cannot change saved pixels.

<details>
<summary>Why use groups and one explicit target?</summary>

[Tiled](https://doc.mapeditor.org/en/stable/manual/layers/) demonstrates inherited
group state. [Inkarnate](https://help.inkarnate.com/en/articles/4641701-layer-panel)
distinguishes object and paint targets. [Krita](https://docs.krita.org/en/reference_manual/layers_and_masks/group_layers.html)
documents pass-through and isolated groups. Campaign GM uses one target to
prevent accidental edits. Pass-through preserves pixels at unchanged order and visibility.

[Foundry's tile lock](https://foundryvtt.com/article/tiles/) protects
overlapping drawings. Here the layer list remains available for inspection
and explicit unlock. The GM can expose a drawing for editing without
changing what the audience may see.

</details>

## Guard each change

Require the [trusted GM channel](rpc.md#trusted-gm-calls) for layer edits and
reversals. Check the linked data session's current read and write authority
and rights to every affected asset. Recheck before receipt lookup or retry.
Omit these actions from ordinary discovery. Deny forged roles, direct requests,
generic writes, batches and history calls that would bypass this rule.
Include layers in dependency checks on map deletion, recalibration and
[image replacement](rpc.md#private-image-replacement). Preserve unrelated edits.

**Delegation remains open.** Keep artwork changes with the GM. An
alternative would let a CLI submit a bounded placement or paint plan for
review. Revisit only with a separate decision on preview fidelity, target
guards and agent limits. Existing [map tools](map-tools.md) grant no such
authority.

1. Capture IDs and expected versions at the start. The [owner](owner.md)
   rechecks effective state along both paths, membership and absence, order,
   content, relevant geometry and media in the serialized transaction.
   Guard parent and insertion point by ID. Reject stale versions even if the
   old order returned. Show the conflict privately and require a new decision.
2. Bound depth, row count, decoded area, work, request, [snapshot](sync.md#large-replies)
   and complete inverse before committing. Store the exact change, fresh
   versions, tombstones, revision, private journal group and receipt together
   in [one commit](save.md#commit-protocol). Rejection changes nothing.
   An exact authorized retry returns the same receipt without another edit.
3. Confirm one eligible [Undo or Redo](history.md). Restore exact prior or
   subsequent values with fresh guards and a new key. Protect referenced media.
   Never rewind unrelated work or replay gestures. After a lost reply suspend
   dependent writes and reconcile the same key. Unknown storage outcomes require
   [exclusive recovery](save.md#failure-semantics) with sidecars intact.
4. [Catch up](sync.md#subscribe-without-a-gap) in whole groups. Suspend stale
   edits, preserve drafts and isolate old epochs. Refresh hit targets and
   old and new footprints together. Reuse unchanged images. [Measure](map-checks.md#workload-budget)
   preview, commit, memory and recovery on deep stacks and overlapping artwork.

Reopen offline from validated rows and required bytes. Version the stack
separately from calibration. Preserve flat maps under the existing
[format rules](migration.md#format-and-compatibility). Never infer parts from a scan.

### Trial capacity

Start with 128 rows per map, depth eight below root, 128 UTF-8 bytes per
name and 512 placements. Restrict each image and the editing canvas to the
[current media envelope](../../pkg/artwork/raster.blood) of 4096 px per side
and 8,388,608 pixels. Larger legal map coordinates remain valid for existing
uses. Explain the limit and refuse layer creation or composition there.
Never crop or rescale silently.

Process bounded regions in paint order. Trial 33,554,432 source
pixel visits per composite and a 128 MiB decoded artwork cache per process.
Count each sampled placement pixel, populated terrain tile pixel and
underlay pixel once per complete composition, including overlaps.
Evict recoverable pixels before admitting more. Count scratch planes,
approved frames and pinned work separately. Bound each allocation and refuse
over-budget work before committing an unrenderable stack. Charge the GM
worst case with all rows visible. Compute public limits independently using
only eligible inputs. Keep the last coherent view through cancellation.
Measure cold and warm cases at the
[map workload limits](map-art-checks.md#visible-map-editing) before fixing caps.

## Keep player output separate

[Stage](presenter.md#private-construction) starts from explicitly chosen, eligible
public inputs, independent of GM visibility and locks. Showing a row grants no
eligibility. Hiding it cannot retract public content. Expose that difference
to the GM at review. Resolve each placement independently, including copies of
the same image. Omit private rows before layout, cropping or composition. Use
only the relative order of included drawings. Mask concealed areas opaquely.
Exclude names, selections, private metadata and cached GM pixels. Reject
unsafe artwork. The GM checks the actual image for baked-in secrets during
eligibility review and checks exact pixels again before delivery. A digest
alone cannot identify a secret.

Keep a private, versioned eligibility decision per placement or painted
leaf, scoped to its exact saved content and media versions. A separate
guarded GM action can include or exclude a reviewed input. Check asset
rights and the saved bounds, position, content and source versions. A
move or content change returns that use to private. Visibility and
stack order alone preserve eligibility, never a captured review. Copies
start private. Never infer clearance for the surface behind a
removed drawing. Follow [the rules for exposed ground](presenter.md#editable-maps).

Record the membership, order, geometry, eligibility, content, media and fog
consulted during construction, including absence. A changed dependency
invalidates approval even after Undo.
Only [Publish or Resume](presenter.md#serialized-transitions) can deliver the
reviewed flat frame. Edits cause zero player deliveries or redraws.
[Safety stops](presenter.md#idle-and-reconnect) still override Pause.
