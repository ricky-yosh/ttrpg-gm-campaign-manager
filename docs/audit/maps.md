# Which map paths can the new editor reuse?

[Audit](README.md) · [Map gestures](../architecture/map-edits.md) · [Map design](../design/README.md#map-editor) · [Queue](../../PROGRESS/queue.md#q54)

**Source review at `11a7071`.** The beta supports private marker moves,
fog and a flat image. A canvas stack named `terrain` and a road brush
do not implement editable layers or textured strokes. The structural
prototype remains [proposed](../architecture/map-decision.md). The checks
below are source pointers, with no new runtime or visual comparison result.

## Enter the map

[`draw`](../../pkg/gmmap/draw.blood) offers previous and next map, Details, import, five tools, grid and zoom. Empty Map points back to Records or import. An upload needs explicit New map or eligible Replace. Keep loading, Retry image, discard, hidden marker and paused-on-stale feedback. [`key` and `pointer`](../../pkg/gmmap/input.blood) also accepts Home to fit, +/−, N to cycle markers, arrows, Space for the brush, Enter to finish and Escape to cancel. A pointer release outside the canvas cancels.

Compare [movement](../design/README.md#d18), [fog](../design/README.md#d19) and [notes](../design/README.md#d20). “Reveal button and canvas keep every sample private and send maximal changed spans” and “keyboard arrows preview a pin until Enter and Escape cancels” in [draw tests](../../pkg/gmmap/draw_tests.blood) are private controls. Keep both when adding a separately authorized public path. [Camera math](../../pkg/gmmap/camera.blood) serves a single board. [`install`](../../pkg/gmmap/state.blood) fits on map identity change and falls back to the first marker when selection disappears. No independent second camera or standalone player ruler follows.

## Trace a private change

| Boundary | Existing path and checks | Gap to close |
| --- | --- | --- |
| Records and guards | [MapRecord, Pin, Token, Fog](../../pkg/maps/records.blood), [map_body](../../pkg/gmforms/map_records.blood) and [validate_edit](../../pkg/maps/edits.blood) cover calibration, markers, one mask and an image reference. [Grouped edit tests](../../pkg/model/edits_tests.blood) reject token, fog and replacement bypasses. | Add versioned tree, placement and tile dependencies including absence. Protect deletion, reparenting, recalibration and generic edits. Keep the scan flag separate from public approval. |
| Input and feedback | [pointer and key](../../pkg/gmmap/input.blood) → [begin, preview, release](../../pkg/gmmap/gesture.blood) → [Drag and Brush](../../pkg/maps/preview.blood). Release consumes local state before sending a move or changed spans. [Canvas tests](../../pkg/gmmap/draw_tests.blood) exercise blur, keyboard, one release and remote changes. | [refresh](../../pkg/gmmap/state.blood) and [paint](../../pkg/gmmap/paint.blood) have fixed passes for image, parts, fog, grid, markers and private feedback. Add an explicit editable leaf and refresh both footprints. Author `trace` thins long paths. That loses required terrain samples. |
| CLI and owner | [request](../../cmd/campaign/args.blood) routes `pin.move`, `token.move` and `fog.edit` through [perform](../../pkg/engine/dispatch.blood) and [maps.edit](../../pkg/maps/edits.blood). [Guard tests](../../pkg/maps/edits_tests.blood) and the [cell oracle](../../pkg/maps/oracle_tests.blood) check destinations, snapping and spans. | Keep fog and paint independent. Add bounded artwork commands and the [stroke oracle](../architecture/map-art-checks.md#stroke-oracle). Compare CLI changes in an already open window through stale input, receipt loss and watch recovery. |
| Save and reversal | [write, plan, persist](../../pkg/engine/commit.blood) admit a watchable post-state and [history.prepare, reverse, accept](../../pkg/history/history.blood) track session inverses. [History tests](../../pkg/history/history_tests.blood) check gesture limits, geometry, pins and structural reversal. [Stream tests](../../pkg/engine/stream_tests.blood) include large fog rows. | Extend complete inverse admission, version checks and media retention to the tree, contributing textures and both sides of every changed tile. Test [Watermill](../architecture/map-art-checks.md#watermill-fixture), offline reopen and stale reversal. |

## Where access can leak

[login and scoped](../../pkg/runtime/sessions.blood) map full ordinary
connections to `local`. A reduced grant set gets a resumable caller with
the same grants for that owner. [Session tests](../../pkg/runtime/sessions_tests.blood)
check proof and binding. [authorize](../../pkg/runtime/policy.blood) and
[catalog requirements](../../pkg/catalog/catalog.blood) separate inherited
control and ordinary method grants. [Policy tests](../../pkg/runtime/policy_tests.blood)
check that split. [Discovery](../../pkg/runtime/owner.blood) and its
[catalog tests](../../pkg/catalog/catalog_tests.blood) filter whole methods.
The state stream still serves full rows. This does not establish a revocable
per-object permission.

- [`validate_edit`](../../pkg/maps/edits.blood) prevents swapping an existing digest, yet an ordinary guarded `campaign.edit` with `state.read` and `state.write` can change `publicImage` on that scan. [Replacement](../../pkg/engine/media.blood) adds restrictions. Neither path grants [review or publication](presentation.md#follow-a-reveal).
- CLI [help](../../cmd/campaign/output.blood) groups moves, fog and reversals
  under `npc.update`, and structure tools under `map.site`. Check every
  advertised command independently before splitting rights.
- Ordinary `state.read` covers [receipt.get and history.status](../../pkg/engine/reads.blood).
  The former looks up a key. [write](../../pkg/engine/commit.blood) hashes
  trusted class, method and raw request for retries. Neither alone binds
  the saved effect to an individual caller's current rights. [Reversal tests](../../pkg/engine/reversals_tests.blood)
  and [owner retry tests](../../pkg/engine/owner_tests.blood) need cross-caller
  status, receipt, Undo and Redo denials after revocation.
- [media_get and replace_image](../../pkg/engine/media.blood) resolve
  bytes by digest. [get_part](../../pkg/engine/chunks.blood) checks offset
  and reader continuity. A connection pin protects retention. It cannot
  prove access to a specific placement, texture or tile. Close all three
  gaps before granting [scoped map operations](../architecture/map-access.md).

## Where transparency disappears

CLI [local_media](../../cmd/campaign/media.blood) and [GM upload](../../pkg/gmmedia/upload.blood)
share [load and convert](../../pkg/imageimport/load.blood). The [three-pixel test](../../pkg/imageimport/load_tests.blood) explicitly expects white and
pink for transparent and half-red pixels. [artwork.validate](../../pkg/artwork/raster.blood)
accepts canonical RGB8 P6. [apply_import](../../pkg/gmmap/import.blood)
creates a private map or requests guarded flat replacement. [lifecycle.media](../../pkg/lifecycle/package_ops.blood)
validates the referenced map image on reopen.

Changing decode alone would strand large images. [MEDIA_BYTES](../../pkg/catalog/writes.blood),
[remote upload](../../pkg/remote/media.blood), [owner chunks](../../pkg/engine/chunks.blood)
and [GM append](../../pkg/gmmap/media.blood) enforce the P6 budget. Replace the white-PNG expectation in a future implementation. Retain JPEG, P6 identity and path checks. Extend
[chunk tests](../../pkg/engine/chunks_tests.blood), [GM media tests](../../pkg/gmmap/media_tests.blood)
and [media_trial](../../tests/native/media.blood) through [alpha checks](../architecture/source-art.md#transparent-import-checks) and [backup](../architecture/storage-checks.md#cli-artwork-and-backup).
Recheck collection, replacement and backup with shared bytes and separate rights.

## Two boundaries to preserve

**Structures.** [Plans](../../pkg/gmauthor/panel.blood) exposes typed Parts, Roads and Sites controls, including Find assets, Flat stamp and Patch scan. Capturing with Author transfers [points](../../pkg/gmauthor/stroke.blood) into the current draft. [`refresh` and `preview`](../../pkg/gmauthor/state.blood) manage an inspection copy. Check the [offer and roof tests](../../pkg/gmauthor/author_tests.blood) before replacing this form with direct manipulation. [Search](../../pkg/structure/search.blood) serves an approved plot. [09](../design/README.md#d09) illustrates a broader library. Preserve [“brief and ranked catalog are restricted to the approved plot”](../../pkg/structure/search_tests.blood) and [“two moves preserve the entrance, attached steps, original patch and independent copies”](../../pkg/structure/editing_tests.blood). An offer arriving during typing cannot open the review or supply GM consent.

[GM actions](../../pkg/gmauthor/actions.blood) request a
private comparison. [handle and apply](../../pkg/structure/plans.blood)
separate ordinary proposals from GM review and Apply. [plans tests](../../pkg/structure/plans_tests.blood)
exercise stale grants, selection and occupancy. [Road edits](../../pkg/roads/edit.blood),
[fit_leg](../../pkg/roads/fit.blood) and [passage](../../pkg/roads/passage.blood)
separate geometry from access. [Road tests](../../pkg/roads/roads_tests.blood)
exercise spur refits, fixed forks and private routes. An artwork group cannot
move an entrance, infer access or approve its own refit.

**Players.** Owner [control](../../pkg/engine/dispatch.blood) stages via
[map_candidate](../../pkg/artwork/projection.blood). A clean tracing skips
the scan and markers. Map composition uses [public_parts](../../pkg/structure/layout.blood),
opaque fog and clipped dots. [Projection tests](../../pkg/artwork/projection_tests.blood)
check hidden routes and partial concealment. [render_trial](../../tests/native/render.blood)
and [Presenter](../../pkg/presenter/owner.blood) are starting points for
[paired pixel checks](../architecture/map-art-checks.md#player-pixels).
Neither a private draft nor a saved edit publishes. [Live Play](../architecture/live-play.md)
needs separate gesture authority and evidence for pre-drop public token movement
with measurement or continuous reveal inside an approved region. Only the
pinned safe scene may supply pixels. No mirroring or newly fetched private art.

Next → [Gesture checks](../architecture/map-checks.md) · [Reversal controls](settings.md#reversal) · [Actual delivery](presentation.md)
