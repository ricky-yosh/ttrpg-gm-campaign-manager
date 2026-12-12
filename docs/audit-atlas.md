# Native Rust atlas acceptance audit

Scope: [Map requirements](map-requirements.md), [Maps and exploration](maps.md),
the current rather than historical portions of the [Maps/Locations design
brief](maps-locations-design-brief.md), and atlas-related [Locations](locations.md).
This is a read-only source/evidence audit of the native migration as of
`b682c72`; not a fresh suite run or a claim of physical, optimized-release,
other-OS, or original-package qualification. Legacy React/Tauri descriptions
are behavior references, not current native implementation evidence. All
recommended future verification below uses disposable fictional artwork,
neutral fictional characters and generic drawings, not real-world scenarios.

## Matrix

**Verified slice** means both implementation and specific documented prior
acceptance exist for that bounded slice. **Partial** includes known UX or
evidence gaps. **Deferred** means unapproved, outside current safe native
scope, or explicitly excluded. An earlier passing exact binary pair does
not prove a subsequent pair; see the [migration ledger](rust-migration-checklist.md)
for actual tested hashes and historical failures.

| Requirement | Native implementation / documented evidence | Assessment and remaining acceptance |
|---|---|---|
| M1 — normalized non-square artwork coordinates, inverse camera conversion and exact persistence | `map_canvas.rs` `Geometry`, normalized serialization and non-square fit/inverse unit tests; real CLI `normalized_map_coordinates_roundtrip_exactly_through_cli_and_storage`; [map authoring](native-map-authoring-proof.md). | Verified slice. Keep independent exact saved coordinate and camera readback on current pair; do not treat desktop pixels as accepted map coordinates. |
| M1 — two-point artwork calibration, explicit known reference distance and units, no movement of existing placements | `map_display_tools.rs` exact reference-point form and whole-map acknowledgement; `map_calibration_grid_snap_and_measurement_resolve_through_the_cli`, `map_geometry_numeric_failures_are_structured_and_read_only`; [native visual tools](native-map-display-tools-proof.md). | Verified bounded slice. Recheck actual rejection/unchanged raw map on invalid or coincident points and calibration change with retained pins; no broader real-world use or inferred scale. |
| M2 — None/Square/Hex (both orientations), size and alignment, independent grid drawing and snapping | Same core journey; native visual tools exposes grid mode, display, size, alignment, orientation and snap. `grid_overlay_is_visual_bounded_and_handles_square_and_hex` covers both visual forms; rendering capped at 2,048 lines. | Verified core/native bounded slice; comprehensive actual native gesture/configuration coverage across all orientations and dense-grid refusal not demonstrated in one current run. Existing positions must remain exact. |
| M1–M2 — explicit distance metrics, units/precision, zero and repeated geometric points | Headless measurement implementation and above CLI journeys, including `map_alternating_diagonal_measurement_is_bounded_for_large_cell_counts`. Native ruler explicitly submits a read-only straight unsnapped two-point artwork request. | Partial: richer ordinary headless visual measurement options are not all exposed in native ruler; read-only multi-point/metric controls are not evidenced. Existing native label and host result must remain exact without Save/history changes. No movement-cost, enforcement or real-world application implied. |
| M2 — snap toggle not resnapping accepted data; independent visibility/topology | Core geometry tests and native `calibration_configuration_exact_ack_preserves_every_other_raw_field`; visual tools form. Native authored pin/party point deliberately uses explicit accepted artwork position. | Verified default toggle preservation; do not claim native local snapping for all object/tool types or generic resnap operation. Exact current actual coverage across map types remains limited. |
| M3 — independent linked fictional NPC and creature identities, protected reusable source and distinct instances | CLI `creature_tokens_and_movement_resolve_through_the_cli`; `creature_catalog_view.rs`, [native fictional creature registry/markers](native-creature-markers-proof.md), explicit create exact active definition, instance metadata and historical source preservation. | Verified bounded metadata/placement slice. External bestiary library/import/synchronization and full provider field editors are separate owner decisions. No encounter, attack or combat-state engine implied. |
| M3 — marker placement, selection, removal without deleting linked record; missing/archived/duplicate identity preservation | `creature_catalog_view.rs`, `maps.rs`, `map_canvas.rs` topmost/kind-aware hit tests; actual canceled placement, explicit confirm/remove and independent raw package proof in native creature-markers. Record lifecycle archive-first with explicit permanent deletion and historical identity guards. | Verified bounded single-cell center marker. Native GM marker rendering is generic colored anchor/label rather than full token artwork/footprint rendering; no claim of multi-cell anchors, resize/rotate, cross-map transfer or in-play conversion. Player markers intentionally generic and separate. |
| M4 — local neutral tabletop marker ghost, accepted position unchanged before confirm, cancel/no-op, one commit/undo and stale rejection | `map_canvas.rs` `semantic_token_drag_requires_exact_host_preview_before_single_confirm`, canceled/stale/off-map gesture tests; CLI creature-token journey; [map authoring](native-map-authoring-proof.md), [native large atlas](native-large-atlas-x11-proof.md) and [camera](native-camera-coalescing-x11-proof.md). | Verified bounded neutral decorative-marker drag/one explicit confirm; no automatic routing, rules or resource changes. Core supports richer queries; multi-waypoint native drag/editor is not evidenced. Do not extend into real-world targeting, route or violence mechanics. |
| M5 — temporary vs retained graphics and safe bounds | `map_annotation_view.rs`, [native private decorative outlines](native-private-decorative-outlines-proof.md), exact private artwork point, image-pixel circle/sector line art, local distinct tint, explicit review/cancel/confirm and remove, exact raw readback/no-op/Undo, held player byte equality, malformed acknowledgement recovery without replay. | Verified **only generic nonprojectable private artwork decoration**. Attack-area mechanics and actor/target/weapon/coverage/adjudication or player projection are intentionally excluded; the audit does not promote them to implementation work. Native freehand direct handles are not claimed. |
| M6 — persisted terrain fog in map coordinates, clipping/bounds, explicit GM preview, one history entry | CLI `player_map_fog_visibility_and_frozen_checkpoint_are_private_and_persistent`, `map_visibility_relink_cleanup_undo_and_failed_projection_are_atomic`; `map_display_tools.rs` local bounded rectangular brush, explicit staged confirm/cancel, accepted translucent GM toggle. | Verified fixed normalized mask and bounded rectangular reveal/conceal with actual GUI evidence; no lighting, walls, pathfinding or automatic vision. Prior broad suite map-display failure preserved; separate exact corrected timing verifier passed (see evidence below). |
| M6 — independently hidden/visible pins, neutral markers and party; explicit public label/title; no implicit reveal from knowledge/navigation | `map_view.rs` Show/Hide selected and explicit label; private GM inspection; public renderer consumes only typed safe raster and public generic markers. [Native visual map tools](native-map-display-tools-proof.md), CLI fog/visibility journeys and [player links](native-player-links-proof.md). | Verified bounded default-private release. Public icon/artwork per pin or character marker is not implemented by generic public marker renderer; no implicit disclosure permitted. Explicit safe public link summaries are distinct from map marker rendering. |
| M6 — separate player-safe saved projection, held Live, independent Next, Resume, Stop | [Native large atlas](native-large-atlas-x11-proof.md), [projector policy and cutover](native-cutover-readiness.md), [native private outlines](native-private-decorative-outlines-proof.md); exact redacted raster plus public marker allowlist, no GM model reuse. | Verified synthetic prior pairs; physical display/projector environments remain external gates. No public ghosts/ruler/private outlines and no implicit publish from ordinary edit/navigate. |
| M7 — imported artwork map directory/name/kind, several attached or unattached maps and stored artwork | `map_authoring.rs` New Map/metadata, independent attachments and `map.create`; [map authoring](native-map-authoring-proof.md), [background image jobs](native-image-jobs-proof.md), CLI `prepare_real_image_files_without_campaign_mutation_and_reopen_map`. | Verified prepared-only then explicit Create, separate Save, shared importer managed bytes. Map kind labels exist; no proven kind-specific default UX. Full visual map-library view and mini-map explicitly deferred. |
| M7 — existing linked pin create/edit/remove/party marker and linked map shortcut, source record preserved | `map_authoring.rs`, `map_view.rs` exact Open linked location/map, guarded staged point and whole map update; [map authoring](native-map-authoring-proof.md), `campaign_history_covers_creation_updates_deletion_and_noop_without_restart`. | Verified ordinary bounded placement/edit/cleanup, including [paged exact attachment, pin, linked Location and destination Map choices beyond index 256](native-map-authoring-pager-proof.md) with explicit local Discard/Cancel and one independent saved update. Current source pins explicitly point to Location, not arbitrary record types or multiple map targets. New associations require an owner decision; no silent schema expansion. |
| M7 — atomically create new Location and pin, explicit parent/destination and no orphan on cancel | `map_pin_location_view.rs`, [compound pin proof](native-compound-pin-proof.md), typed `map.pin.createWithLocation`; real CLI integrated atlas journey. | Verified one compound authoring/history operation, default unknown/hidden, exact cancel/undo/recovery and saved readback. No automatic appearance, party motion or knowledge change. |
| M7 — location hierarchy, Maps of/Open distinct from Appears on/Locate; duplicate names exact, archive-safe | [Hierarchy navigation](native-hierarchy-navigation-proof.md), [Location atlas navigation](native-location-atlas-navigation-proof.md) and [preparation](native-location-atlas-preparation-proof.md); exact map/pin composite checks, source owner, camera center/selection checkpoint; import seeded location, attach existing and local unarmed pin-form handoff. | Verified explicit typed read navigation/authoring handoff. Thumbnail previews in Location Maps card not evidenced; preparation chooser bounded 32 exact choices, not full arbitrary-size library pagination. |
| M7 — nested maps, restore prior view; full selected-location right-hand preview | Native semantic workspace Open/reuse, Back/Forward, independent exact camera and Locate selection; actual [camera coalescing](native-camera-coalescing-x11-proof.md) and [Location atlas navigation](native-location-atlas-navigation-proof.md). `gm_map` selected pin links/history controls exist. | Partial: no comprehensive resizable/collapsible inline right-hand Location detail/child/art/thumbnail inspector beside canvas, narrow-pane overlay equivalent or full explicit map breadcrumb/tree claimed. Ordinary selected-pin action opens dossier separately; map-framing persistence verified, not every inspector preference. |
| M7 — archive and permanent map deletion/update reference cleanup, historical links and undo | Generic `record.archive`, explicit settled permanent deletion preview/confirmation; `map_visibility_relink_cleanup_undo_and_failed_projection_are_atomic` and integrated CLI fixtures, [migration ledger B/C lifecycle](rust-migration-checklist.md). | Verified headless cleanup and [dedicated native map lifecycle journey](native-map-record-lifecycle-proof.md): archive/restore preserve exact links, preview/Cancel/explicit Delete clear only expected incoming shortcut and attachment, authoritative Undo/Redo and exact saved readback, held Player unchanged, fresh session-only history empty. Never use original package as fixture. |
| M8 — explicit ordered visits/beat plans with stable map/pin provenance distinct from movement, knowledge and Presenter | CLI `session_places_are_explicit_ordered_historical_and_persistent`, native [session place authoring ledger](rust-migration-checklist.md), [Session navigation](native-session-navigation-proof.md), [Connected sessions](native-connected-sessions-proof.md), [selected pin history](native-pin-session-history-proof.md). | Verified explicit historical fixed-location versus current pin provenance, repeated visits, exact reciprocal read-side lookups. Session read-mode Locate on precise original composite pin is a documented remaining UX gap; read-only whole map or location Open does not prove Locate. |
| M9 — Save/reopen/move/copy package and managed map art, exact unrelated data, failure atomicity | `asset_import_and_corrupt_or_missing_assets_keep_active_campaign`, `verified_save_copy_preserves_committed_campaign_and_checkpoint_without_touching_source`, normalized coordinate and integrated atlas CLI journeys; native map import/reopen, compound and private outlines readback proofs. | Verified multiple synthetic scenarios and database compatibility ledger; representative *copied* actual older user package and full cutover migration acceptance still required. No original data used in this audit. |
| M10 — representative bounded maps, memory/time, continuous rendering and responsive interaction | [Headless large-map baseline](native-large-map-baseline.md) uses 4096×3072 synthetic artwork, 256 pins, 32 public markers and bounded repeated queries; [native actual large atlas](native-large-atlas-x11-proof.md), [camera coalescing](native-camera-coalescing-x11-proof.md), shared cache reuse evidence in migration checklist. | Partial observational baseline on earlier binary pairs; not current optimized FPS/latency budgets or worst-case diverse artwork, multiple panes or sustained pointer/large directory performance. Establish current agreed neutral visualization performance targets and reproduce on representative Linux hardware; physical output remains separate. |

## Evidence limitations and safe follow-up priorities

1. Reconcile existing complete selected/broad reports, not compile-only claims.
   The historical `689dc52` [broad snapshot](native-broad-debug-regression-689dc52.md)
   was 53/63 passing and included a map-display failure. The migration ledger
   records a separate exact **generic display timing verifier** pass against
   pinned `3954b95c…` / v27 `cecef426…` (191.87 seconds, strict existing
   status, geometry, overlay, raw readback and privacy assertions; report
   `/tmp/final-broad-map-display-timing-proof/report.json`). This supersedes
   that individual timing observation, not the entire broad snapshot. The
   current source includes later changes; run selected safe map authoring,
   fog/display, compound, outlines and Location/Session navigation regressions
   on the final chosen pair with exact hashes, and preserve failures.
2. Largest safe UX gap is the comprehensive read-only selected Location
   preview within the map pane: exact linked owner/child cards and safe private
   art, width-aware collapse/overlay, explicit dossier navigation, independent
   canvas framing, no hidden publication or mutation. Add actual duplicate-name,
   archived and dirty-draft navigation evidence; this is not a map editor or
   targeting feature.
3. Next smaller safe navigation gaps are Location atlas thumbnails, Session
   exact Locate (owner-approved historical semantics: original versus current
   pin provenance must never be silently reinterpreted), and bounded explicit
   directory paging beyond the current chooser limit. Verify no write beyond
   the intended private workspace position and no player state change.
4. Current physical/release acceptance is distinct from product functionality.
   Re-run representative neutral atlas artwork rendering/gesture performance
   on the final optimized Linux candidate and record actual pointer response,
   memory, image-decode and camera checkpoint bounds; avoid claiming sustained
   FPS or monitor behavior from software-rendered virtual screenshots.
5. Do not convert exploratory open choices from §12 into requirements; generic
   artwork decoration remains private and nonprojectable. No attack algorithms,
   combat adjudication, targeting, real-world movement or weapon behavior is
   prescribed by this audit.

## Focused actual acceptance on the pinned final Debug pair

Separate local proof, not the official broad reruns; no tracked verifier or
production source edits. A temporary script `/tmp/verify-neutral-atlas-final.py`
(SHA-256 `a83164661fb469053946e454315894a90da6b55743c2f47d379f6a0b2667561d`)
used a private Linux Xvfb/AT-SPI desktop and software Vulkan, separate actual
GM and Player windows, and a newly seeded 400×300 monochrome paper-art fixture
with one private Location/pin. No real map, character interaction or targeting
feature was exercised. The final attempt isolated HOME, XDG_STATE_HOME, cache,
config, data and runtime directories; a forwarding relay logged exact wire
requests and genuine responses, without delay or reply injection.

- Pinned host `/tmp/native-migration-final-pair/campaign` SHA-256
  `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`;
  native sibling SHA-256
  `ff99e527cb4e0bb97eb914626d34148960b67b82cea1b96cab048740099b066a`;
  hashes matched before/after. Evidence `/tmp/neutral-atlas-final-proof2`,
  exit 0; wire SHA-256
  `1e72206849afd12665758a273f5d00223dcda346b3f413b6abec7c4ffbf4da0c`.
  80/80 paired successful replies, including six ordinary automatic recovery
  checkpoints in the isolated private store, no extra authored Save.
- Five explicit `map.configure` changes: initial None to visible Square,
  visible Hex pointy, visible Hex flat, hidden Hex flat, then None. Accepted
  revisions 2–6; snap preference enabled on the first change, remains enabled
  when hiding the grid, disabled at the last change. Unchanged 64-artwork-pixel
  visual size, zero offsets, exact accepted pin record preserved throughout.
  Actual screenshot patch (342×252 within the artwork) differs from initial
  plain art by 6,323 pixels for Square, 3,444 pointy Hex, 3,379 flat Hex;
  pointy versus flat differ by 6,693 pixels. Hidden Hex and final None each
  restore **zero** differing pixels in that patch. These observations verify
  actual rendered grid mode/visibility, not a change to accepted placements.
- Actual pointer-selected two artwork points yielded one read-only
  `map.measure` reply, exactly 100 image pixels, revision still 6. No
  physical calibration, pathfinding or gameplay interpretation attempted.
  Actual selected-pin accessibility tree contains `Selected: PRIVATE_PAPER_NOTE
  · private` and the exact `map-open-pin-location` action. No linked-location
  navigation mutation or visibility authorization submitted in this probe.
- Paused a separate Player window after explicit Stage/Play, canceled a
  local fog brush, then explicitly confirmed one separate two-rectangle
  artwork reveal, one Save and Stop. Independent fresh CLI readback proves
  raw campaign equals baseline except intentional final grid, fog and update
  time; retained private pin identical, stopped Live null, saved held
  checkpoint exactly equal. Actual Player before/held PNG bytes identical,
  SHA-256 `1085d8b2924298db694d484f64e6de79119f9a2ace28eb82729571383ba405a1`,
  and player accessibility tree excludes private fixture pin/text.

Initial local probe `/tmp/neutral-atlas-final-proof1` completed the visual and
readback checks but logged five unsuccessful automatic recovery attempts;
the reused older desktop helper did not isolate HOME/XDG_STATE_HOME and the
relay did not record detailed error envelopes. Do not count it as an all-ACK
pass. The separate isolated final attempt above both records error envelopes
and verifies all successful replies plus actual artwork-pixel differences.
No successful recovery write occurred in the initial probe. Both used newly
generated synthetic packages, never an original user campaign. This verifies
the focused neutral visualization slice on the pinned pair; it does **not**
establish complete native ruler metrics, calibration validation, linked-map
navigation, full atlas UX, performance or physical display/release parity.
