# What changes when the GM hides Watermill?

[Map editor · design 12](../design/README.md#d12) · [Q54 in the matrix](matrix.md) · **Accepted scope. Implementation and verification pending.**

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
| Name or rename | Offer a numbered default. Require a bounded, single-line name with visible text. Distinguish repeated names by path and position. Renaming preserves IDs. |
| Add artwork | Choose an [image already admitted to this campaign](../../cmd/campaign/README.md#attach-artwork-to-a-new-map). Preview its stored pixels at native size. The current import flattens PNG transparency onto white. Confirm the top-left map pixel with the whole image in bounds. |
| Reuse a drawing | Place each copy at the front of its layer with a fresh ID. Share only immutable bytes by digest. Move one copy on the map or transfer it to the front of another artwork layer without changing its source or siblings. |
| Organize | Group stalls to hide the market at once. Moving a group preserves IDs, internal order, child settings and map coordinates. Move its children out to empty it. |
| Remove | Confirm detaching a selected image. Erase paint through the terrain tool. Remove only empty, unreferenced rows. List blocking contents or dependencies. Never cascade or collect media. |

No catalog, interchange format or transform tools are required.
[Terrain](../design/README.md#d13) has its own stroke rules.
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
capture or disconnection. Skip unchanged edits. Distinguish pending work
from committed changes. Save and Stage exclude previews.

## Draw in a reproducible order

Store one tree per map. Each row has a stable ID and one parent, root or group.
Record sibling and placement order. Reject cycles, duplicate membership,
dangling references, incompatible kinds and cross-map moves. List the front
row first. Draw back to front, finishing each subtree in place. Groups pass
children through without painting, clipping or transforming them.

Composite visible leaves bottom to top using normal
[source-over (§9.1.4)](https://www.w3.org/TR/compositing-1/).
Use premultiplied linear sRGB with normalized 16-bit RGBA channels. Round each
channel to nearest after each blend, ties up. Convert sRGB at input and final
output. Fully transparent pixels contribute nothing. Cache arrival order,
tile boundaries and zoom cannot change the saved result.

<details>
<summary>Why use groups and one explicit target?</summary>

[Tiled](https://doc.mapeditor.org/en/stable/manual/layers/) demonstrates inherited
group state. [Inkarnate](https://help.inkarnate.com/en/articles/4641701-layer-panel)
distinguishes object and paint targets. [Krita](https://docs.krita.org/en/reference_manual/layers_and_masks/group_layers.html)
documents pass-through and isolated groups. Campaign GM uses one target to
prevent accidental edits. Pass-through preserves pixels at unchanged order and visibility.

</details>

## Guard each change

Require the [trusted GM channel](rpc.md#trusted-gm-calls) for layer edits and
reversals. Recheck binding and permissions before receipt lookup or retry.
Omit these actions from ordinary discovery. Deny forged roles, direct requests,
generic writes, batches and history calls that would bypass this rule.
Include layers in dependency checks on map deletion, recalibration and
[image replacement](rpc.md#private-image-replacement). Preserve unrelated edits.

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

## Keep player output separate

[Stage](presenter.md#private-construction) starts from explicitly chosen, eligible
public inputs, independent of GM visibility and locks. Showing a row grants no
eligibility. Hiding it cannot retract public content. Expose that difference
to the GM at review. Resolve each placement independently, including copies of
the same image. Omit private rows before layout, cropping or composition. Use
only the relative order of included drawings. Mask concealed areas opaquely.
Exclude names, selections, private metadata and cached GM pixels. Reject
unsafe artwork, including secrets baked into otherwise eligible images.

Guard consulted membership, order, geometry, eligibility, content, media and fog,
including absence. A changed dependency invalidates approval even after Undo.
Only [Publish or Resume](presenter.md#serialized-transitions) can deliver the
reviewed flat frame. Edits cause zero player deliveries or redraws.
[Safety stops](presenter.md#idle-and-reconnect) still override Pause.
