# What survives a second map edit?

[Map layers](map-layers.md) · [Terrain](terrain.md) · [Matrix](matrix.md#native-editing)

**Future acceptance.** Run owner cases on Linux and macOS with the [trusted test GM, real ordinary CLI and ordered sink](presenter-checks.md#test-channels).
Use the visible Mac window for gestures and keyboard input. Record the build,
limits, input trace, expected and actual rows, versions, receipts, groups,
stacks and independent pixel comparisons. Keep [screenshots and interaction evidence](verification.md#ui-completion) together. Never use a real campaign.
Repeat the [scoped permission table](map-access.md#scoped-map-checks) for each added operation under J1-M.11 and J1-M.13. Reuse the [transparent import vector](source-art.md#transparent-import-checks) under J3-M.3–4.

## Watermill fixture

Create a 256 × 128 disposable map with a solid white underlay. Place an
opaque red 16 × 16 image at (8,8) on Watermill and a blue 32 × 4 image at
(0,12) on Roads below it. Lock Roads. Add a pin, a token and a concealed fog cell
away from (10,13). Keep an unrelated note draft open. For visual comparison
use a second synthetic town matching the reference framing. Log any art or
scale differences. Use the simple fixture for exact pixels.

- **J1-M.10** Name the drawings and add two same-named empty artwork leaves. Check distinct IDs, stored order and red at (10,13). Move Watermill below Roads. Require blue there and red at (10,9). Group Watermill and the empty leaves below Roads. Hide the group, change one child’s visibility, then show it. Require that child still hidden. Test collapsing independently. Restore visibility. Transfer a drawing and move its group. Retain map coordinates. Detach it explicitly before removing the empty leaf.
  - Place the same admitted art twice in this map, once on another map and independently in another campaign. Change one placement, transfer it, hide it, Undo, Redo and reopen offline without the source. Compare hashes, IDs, positions, ordering, locks, permissions and hit targets with a hand-written inventory. Require untouched peers, underlay, links, pin, token, grid and fog. Remove one use and run [collection](history.md#old-map-images). Remaining users and reversals must still resolve.
- **J1-M.11** Submit cycles, repeated children, invalid names and bounds, foreign parents, unsupported types, nonempty deletion and insertion under a locked group. Race a parent lock, deletion, reorder and order restored under newer versions. Reject stale targets, changing locked descendants via a parent and bypass via map deletion, replacement, calibration, generic writes or an unauthorized reversal. Compare discovery, CLI and direct RPC with explicit action grants and again with broad grants alone. Permitted pin, fog and token edits must still work.
  - For **each layer action** compare one accepted command and one eligible inverse with the [commit protocol](save.md#commit-protocol). Test a boundary-sized inverse then one byte too large. Inject rollback, lose a success reply, retry identical and changed commands, and interrupt a watch page. No partial cursor, visible stack, duplicate effect, wrong target or resurrected approval. Recover exclusively and compare exact old or new tree, content, journal and receipts after a kill. Require empty stacks after owner restart.
  - Restore a backup to a fresh package. Require independently editable artwork and no carried approval. Run the [format refusals](migration.md#future-native-editing-data) on the layer tree. An older writer must leave the entire closed package unchanged.

## Stroke oracle

- **J1-M.12** On transparent terrain, run the [tile-edge example](terrain.md#one-footprint-at-every-zoom) using a reference implementation independent of the renderer. Check the full raster, six row values and texture phase across x = 128. Repeat over opaque blue with Paint and Erase separately. At zero softness require full coverage on rows 8–11 at x = 126. Subdivide and retrace within a stroke. Require the same pixels. A second stroke on the half-covered edge must raise alpha from 32768 to 49152. Keep that value when you split the input into different event batches within each stroke.
  - Generate corner clicks, edge-parallel segments, crossings of both tile axes, repeated samples and a final partial tile. Test smallest and largest admitted diameters, maximum softness, fractional origins and two zoom levels. Compare clipped preview, stored values, Undo and Redo with the independent raster. Outside the footprint require exact original bytes. Never change the fog, grid, pins, tokens, road rules or another leaf.
- **J1-M.13** Paint two leaves from the same texture. Keep an independent copy in a second campaign. Admit a replacement texture for future work, repaint and erase on only one leaf. Clear a tile completely. Compare both campaigns, then save an unrelated note, reverse and redo the stroke in the same session. Reopen offline. Require identical retained pixels, references and permissions on untouched copies and no dependence on a source path or brush replay.
  - Repeat the restoration and format checks with populated tiles. Race a disjoint stroke on the same leaf, lock an ancestor, change geometry and revoke authority. Try missing, corrupt or mismatched media, out-of-bounds paths, an empty stroke and each [work limit](terrain.md#bound-the-work) at and just over capacity. Refuse invalid work before committing. Repeat scope denials and lost replies from J1-M.11. Fail installation, flush, commit and tile fetch separately. Compare complete tuples after recovery. No referenced tile may be collected. Quarantine damaged required bytes and leave only unreferenced media after rollback.
  - Interrupt or reorder a multipart update, revoke access between reads and supply the wrong base. Keep the old coherent view or block incomplete regions. Require no stale hit target, partial stroke or unauthorized bytes. Recover via watch or snapshot and compare at the same head. Drop a reversal reply and verify one stack transfer.
  - Remove only `media.write` from an otherwise authorized CLI and again from GM data access. Deny Paint, Erase, stroke reversal and retries even on a digest hit. Authorized layer reordering still works. Try an ordinary media fetch by tile digest with full grants. Require no tile bytes.

## Visible map editing

For **each tool** run Escape, lost capture, invalid drop, tool or map
switch, no change and data disconnect **before** submission. Require no
command or later replay. Save an unrelated note and Stage during preview.
Require only committed content. **After** submission drop the reply,
disconnect and reconcile by key. Deliver a concurrent pin move while
composing notes. Compare camera, text, composition and selection against
a control. Check only one real pin and [separate live gestures](map-checks.md#gm-gestures).

- **J2-M.7** Match [12](../design/README.md#d12) with Buildings selected, then use Watermill as in the clip. Capture reorder below Roads (0:03), hidden (0:05), restored and locked (0:08), then a refused canvas edit. Repeat in a nested group. Inspect a hidden row, collapse and expand, attempt click-through to the drawing underneath, unlock explicitly and move only the target. Check selection, keyboard reordering, VoiceOver announcements and persistent lock feedback. Cancel a rename and a drag. Reopen and compare the committed stack.
  - Exercise [capacity](map-layers.md#trial-capacity) with 128 rows at depth eight and 512 overlapping 16 × 16 placements. Measure reorder, hide, show, cold reopen, memory and repeated selection with a warm cache. Increase each limit independently by one, including name bytes and sampled area. Require bounded refusal, unchanged selection, no lost input and no missed control renewals.
- **J2-M.8** In [13](../design/README.md#d13) paint a meadow with a 144 px brush and narrow to 72 px at 60% softness around 0:06–0:09. Capture target, footprint, committed edge, erasure, Undo and Redo. Repeat by keyboard, numeric entry and points without dragging. Check coordinates, focus, reduced motion and spoken status. Reproduce the small oracle at two zooms.
- **J2-M.9** On the [matched Mac workload](../research/live-map-benchmark.md#matched-trials) run the [terrain path](terrain.md#bound-the-work) cold and warm. Compare a single visible leaf with nested overlapping drawings and many hidden siblings at the declared stack limit. Measure sample → preview, release → receipt and committed pixels, peak memory, decoded and dirty tiles, transferred bytes, cache evictions, missed frames and lease deadlines. Compare p50, p95 and maximum to the stated trial budgets. Record every refusal.
  - Fill a 4096 × 2048 transparent leaf with 64 horizontal strokes at diameter 128 and zero softness. For x = 0, 1024, 2048, 3072 and y = 64, 192, …, 1984 paint from (x+0.5,y) to (x+1023.5,y). Use a map-sized synthetic opaque texture with RGB8 `(floor(column/128), floor(row/128), 255)`. Require 512 populated 128² tile coordinates and 64 MiB of logical RGBA16 before deduplication. Force a full resync and cold reopen. Check every tile against the expected digest. Require bounded references in the snapshot, viewport-bounded decoding, responsive cancellation, no whole-map allocation per stroke and no player redraw or missed safety deadline. A stall, skipped work or missing pixel invalidates the timing result.

## Player pixels

Use [independent expectations](presenter-checks.md#actions-and-oracle)
with acknowledged A running and again paused. Keep public input off. Exercise the [separate public witnesses](live-checks.md#approved-motion) on an eligible fixture. Inspect all candidates and
drain after each action, including failures. Never accept a blank-only path.

- **J3-M.3** In two independent fixtures mark the red and blue drawings and white ground eligible for player use. Vary private names, private order, private imagery, visibility, locks and an outlying private placement. Preserve the relative order of public inputs. Require identical public bounds, metadata and pixels. Show a private leaf and hide an included leaf in the GM view. Require no automatic eligibility change, Stage or delivery. Stage the same explicit public set again and confirm the expected overlap. Change included order after Review. Refuse stale promotion even after Undo. Stage again, review and explicitly Publish or Resume. Require one exact delivery without GM controls or raw assets.
  - Move an eligible placement and try including it without fresh eligibility. Require refusal. Recheck an untouched copy. Toggle a captured lock after review, then in a separate trial edit an unconsulted private drawing. Only the first change invalidates that review.
  - Separately [compare private underlays](../../PROGRESS/overlap25.md#two-independent-campaigns). Place the [three-pixel PNG](source-art.md#transparent-import-checks) in an open region over eligible blue. Vary the private underlay. Require the blue, blended and opaque samples in order and identical approved output after reopen.
- **J3-M.4** Repeat the [tile-edge stroke](terrain.md#one-footprint-at-every-zoom) on a transparent leaf above eligible blue ground. Conceal columns 128 onwards with opaque fog. Keep markers off the sample points. Mark the opaque texture version and exact saved leaf eligible. Stage the leaf over the ground at native scale. Require red at (126,9), green at (127,9), blended RGB8 `(188,0,188)` at (126,8) and only fog at (128,9) and (129,9). Place a private high-contrast leaf beneath that edge and vary it in a paired run. Compare every candidate pixel and metadata field. Review and explicitly Publish or Resume. Require the exact flat result with no raw texture, marker fringe or private contribution.
  - Mix a private texture into the selected leaf. Refuse inclusion even after completely overpainting its mark with an eligible source and reopening. Fully erase the affected tile, repaint from eligible sources and require fresh eligibility and review. Erase over ground without public clearance in a separate trial. Require opacity or refusal.
  - Separately switch to the [transparent texture](source-art.md#transparent-import-checks) on a fresh leaf over eligible blue. At full coverage with origin zero leave x = 126–128 unfogged. Require blue, RGB8 `(188,0,187)` and `(8,6,4)` across the tile boundary. Verify the partial-coverage vector on the middle texel in another run. Repeat with opaque fog from x = 128 and a different private underlay. No private input may affect any visible sample.
  - Change an included tile during review and test both publication queue orders. Require stale refusal or only the already reviewed frame. Repeat with a lost display and require [fresh blank recovery](presenter.md#idle-and-reconnect).

Next → [Generated replay](presenter-checks.md#qualification-and-replay) · [Physical checks](display.md#physical-checks)
