# Native Rust migration: requirements and acceptance checklist

**Authority:** The owner's current direction is a standalone Rust core, typed
JSON-RPC, a general application CLI, a separate development-only diagnostics CLI,
and native Rune GUI. The Blood handoff and React/Tauri tooling prescriptions are
historical, not target architecture. Keep the existing desktop as a behavioral
reference until verified parity; preserve original `.campaign` packages.

This is a living checklist for the migration. The inspection baseline is
`393a7ba` (2026-12-06). Existing evidence described below is source/test inspection
and prior documented runs unless explicitly recorded in the evidence log. A row is not complete
until the corresponding current-code check has an actual recorded result.
A CLI pass does not establish GUI/platform parity.

## Evidence conventions

- **Reference:** Existing Rust/CLI implementation and a named test; rerun required.
- **Partial:** Some implementation/reference tests exist, but the stated requirement
  needs additional work or evidence.
- **Open:** No target implementation or acceptance evidence yet.
- **Decision:** Substantial product choice needed before the affected work is
  claimed finished; do not block unrelated work.
- **Deferred:** Not a requirement for the current slice, or explicitly proposed
  rather than confirmed. Record owner approval before deferring a confirmed
  requirement from final parity.

Named Rust journeys below are in
[`crates/campaign-cli/tests/journeys.rs`](../crates/campaign-cli/tests/journeys.rs).
Use disposable, synthetic fixtures and leave original campaigns and independent
backups untouched. The existing
[acceptance map](headless-acceptance-map.md), [capability ledger](headless-development.md#capability-ledger-and-next-work),
[readiness decisions](product-readiness/decisions.md), and feature documents are
the source of finer behavioral detail. Where earlier docs describe a prototype
or report an old gap, use current code/test evidence to distinguish it from
implemented behavior.

## Phase A — Standalone backend, CLI, and package continuity

| ID | Requirement and source | Current status; acceptance to record |
| --- | --- | --- |
| A1 | Standalone UI-independent core, shared typed commands for CLI/GUI, no source under the legacy shell. [Architecture](headless-core-plan.md#proposed-architecture) | Partial: core now owns all shared modules; legacy Tauri commands remain a thin adapter. Verify both hosts compile against the same types and no duplicate rules. |
| A2 | Create/open/inspect/save/switch; revisions; preserve unsaved and saved state on rejected edits, failed open, or busy package. [Lifecycle](headless-acceptance-map.md#1-campaign-lifecycle-new-open-inspect-save-switch) | Reference: `author_validate_undo_save_and_reopen_through_real_host`, `failed_switch_and_busy_packages_preserve_working_session`, `rejected_actions_preserve_state_history_and_persisted_package`. Native Rune now implements real New/Open/Save with explicit dirty Save/Discard/Cancel; path-based input pending native dialogs. |
| A3 | Portable package with `campaign.sqlite` and immutable hashed assets; previous database versions readable, future versions rejected, migration preserves records. [Storage](backend-architecture.md#campaign-folder-and-image-storage-v1-decision), [Turso gate](headless-core-plan.md#turso-storage-gate) | Reference: v1–v15 reads/v15 writes, legacy adapter parity; rerun all-features tests plus `full_cross_record_authoring_journey_reopens_in_fresh_process` and `asset_import_and_corrupt_or_missing_assets_keep_active_campaign`. New migrations require old/new fixture evidence. |
| A4 | Verified consistent Save Copy/backup/restore, failure rollback, crash and initial-save recovery; safe asset cleanup considering history/checkpoints. [Storage](backend-architecture.md#campaign-folder-and-image-storage-v1-decision) | Partial: verified committed Save Copy and moved copy reopen implemented via Turso `VACUUM INTO`, tested by `verified_save_copy_preserves_committed_campaign_and_checkpoint_without_touching_source` and core v1–v15 compatibility/atomic no-overwrite tests. Atomic first-save staging/publication/verified adoption and normal failed-stage cleanup now implemented; abrupt-termination staging recovery, unsaved draft recovery, power-loss durability, retention/GC and native GUI recovery messaging remain open. |
| A5 | Typed discoverable actions, JSON-RPC stdio framing, structured errors, stale-revision checks, meaningful exit status, one writer per open package. [Contract](headless-core-plan.md#contract-to-design-before-expanding-features) | Partial: input schemas, protocol/errors and lock behavior implemented; output schemas and ordered events/reconnect, long-operation status/cancel and retry identity remain. Existing `protocol_errors_and_notifications_do_not_corrupt_stream`, `cli_run_drives_child_host_and_returns_operation_exit_status`, `cli_run_forwards_large_open_inspect_and_save_responses`, busy/rejection journeys. Add contract and consumer tests for new methods. |
| A6 | General application CLI exposes all application capabilities without simulating clicks; separate diagnostics CLI only under default-off development feature, controlled failure and synthetic fixtures, absent in shipped builds. Owner migration decision. | Partial: default-off `campaign-debug` now has deterministic temporary-domain fixtures, real controlled stale and save failures, cleanup and gated binary. General CLI coverage expands with workflow slices; verify final distribution artifacts at cutover. |
| A7 | Undo/redo at semantic edit boundaries, no-op/rejection safety, separate navigation/presentation history. [History](backend-architecture.md#undo-and-redo) | Reference for campaign edits: `campaign_history_covers_creation_updates_deletion_and_noop_without_restart`, `npc_creation_is_undoable_through_the_compatibility_endpoint`, `item_fields_and_inventory_history_restore_compound_values`. Baseline history is in memory and bounded; persistence policy remains a decision. GUI gesture/text grouping and presentation separation need evidence. |

## Phase B — Records and GM preparation/run/review

| ID | Requirement and source | Current status; acceptance to record |
| --- | --- | --- |
| B1 | NPC identity/dossier, editable rich notes, public description and distinct banner/portrait/token art, GM reference/statblock (D&D 5.5e), stable links. [NPC design](npc-presentation-design.md), [data model](data-model.md#statblock-field-sets) | Reference: NPC journey/cross-record journey; native read/edit/cancel, responsive pane layout, artwork, links and custom-field display require GUI verification. |
| B2 | Location hierarchy/tree, parent-cycle prevention, breadcrumbs, maps-of/appears-on, private/public dossier and contextual associations. [Locations](locations.md) | Reference for saved core records, hierarchy, maps; native search/tree/tab/draft interactions pending; v15 explicit public knowledge proven headlessly. Exercise invalid parent and unchanged saved package, linked-map navigation and reopen. |
| B3 | Faction basics and stable NPC affiliation, plus hierarchy, chart/member/ally/rival relationships and visibility. [Factions](factions.md) | Partial: basic records and affiliation tested in cross-record journey; chart and extra fields were session-only prototypes, final relationship lifecycle is a decision. Test hidden parent/visible descendant projection, persisted structure, cycle rejection, and no conflicting ownership. |
| B4 | Shared party inventory; validated quantities/gold, public notes; draft/save/cancel; player-safe live/paused view. [Inventory](inventory.md) | Reference for records/history: `item_fields_and_inventory_history_restore_compound_values`. Native editor/projection and pause snapshot open. Item-catalog links, individual inventories and transfers are deferred pending explicit scope. |
| B5 | Item catalog with stable typed custom field definitions, choice order, unset/zero/false distinction, draft and delete semantics, search/sort/column preferences, no unintended inventory award. [Items](items.md) | Reference for core compound history and records. Native table and draft/confirmation tests pending. Catalog remains GM-only pending owner decision about separate explicitly authored public cards; no implicit public exposure. Field editing/deletion and advanced templates remain deferred. |
| B6 | Story thread title/origin/status, public/private separation, rich notes, links and status-grouped directory. [Story threads](story-threads.md) | Reference for saved records and links via cross-record journey. Native authoring/draft pending; story-thread output remains GM-only pending owner decision about separate explicitly authored public cards. |
| B7 | Game sessions: metadata, upcoming/previous, four note documents, ordered beats and status, stable references, quick capture, draft/cancel, persisted review history. [Sessions](sessions.md) | Reference: `session_preparation_and_review_persist_through_the_cli`, `session_creation_and_update_share_normalization_and_noop_behavior`, `session_references_and_backlinks_resolve_through_the_cli`. Native editing, quick capture and session workspace tabs open. Explicit visits/per-beat places in M8. |
| B8 | Explicit stable-ID/kind links, computed backlinks, graceful missing targets, rename resolution, archive/delete lifecycle. [Relationships](headless-acceptance-map.md#9-supported-relationships), [sessions](sessions.md#find-connected-sessions) | Partial: session-specific links/backlinks and item/map deletion exist. Archive-first lifecycle approved by owner; permanent deletion requires explicit confirmation. General bounded directional reference/backlink queries and v16 archive/restore/confirmed permanent deletion implemented. Native lifecycle and backlink UI pending; test lifecycle cleanup/undo, re-exposure safety and per-campaign isolation. |
| B9 | Rich notes preserve Plate document data (including images, columns, captions, unknown nodes); native editable equivalent, selection/clipboard/IME/undo, no lossy conversion. [Visual notes](data-model.md#visual-notes-and-document-format), [Rune gates](headless-core-plan.md#rune-feasibility-gates) | Partial: core stores notes and assets. Build fixture-based round-trip and actual editing proof including unknown nodes and undo. A plain-text field is not sufficient parity. |
| B10 | Image import and conversion: content sniffing, still PNG/JPEG/WebP, size/pixel/decoder limits, orientation and alpha, WebP reuse, no recompression on save, nonblocking prep, one accepted undoable edit. [Image import](image-import.md) | Partial: the converter and its tests now live in standalone `campaign-media`; the legacy host delegates to it. Headless `asset.prepareImage` accepts real files, validates/converts and returns data URL plus dimensions; native picker/draft UI remains. validate malformed, too-large and animated images, no side effects on cancel/failure, assets survive reopen. |

## Phase C — Maps, exploration and tactics

Map IDs M1–M10 are from [confirmed requirements and acceptance journeys](map-requirements.md#10-public-contract-acceptance-journeys).

| ID | Requirement | Current status; acceptance to record |
| --- | --- | --- |
| M1–M2 | Normalized coordinates, two-point calibration and units, non-square images, None/Square/both Hex grids, deterministic snapping, independent visibility/snap, straight/equal/alternating/hex distances. | Reference: `map_calibration_grid_snap_and_measurement_resolve_through_the_cli`, `map_geometry_numeric_failures_are_structured_and_read_only`, `map_alternating_diagonal_measurement_is_bounded_for_large_cell_counts`. Native canvas calibration and ruler proof pending. |
| M3–M4 | Stable NPC and individual creatures from reusable protected definition, placements independent of identity, ghost path preview/cancel/commit; one undo per move, no stale commit. | Reference: `creature_tokens_and_movement_resolve_through_the_cli`. Single-cell center anchor only; explicit visibility now core-supported; native real token ghost drag, confirmed move and undo verified; footprints/size/rotation and cross-map transfer remain. Full external bestiary/encounter rules not implied by this slice. |
| M5 | Attack-area geometry aids (cone/circle etc.), resize/rotate, temporary vs retained, invalid bounds. | Partial: generic private circle/sector map drawings with typed preview, retention, editing and removal, explicit units and bounds, fixed origin, revision/history, v14 migration and CLI persistence verified. Native drawing controls and explicit player visibility pending; no target selection or automatic adjudication. |
| M6 | Independent fog and object visibility (pins/enemies/templates/ghosts); explicit publication with no private fields; pause holds old frame. | Partial: v12 normalized fog strokes, independent pin/token/party visibility and public labels/title, fresh redacted raster + generic allowlisted markers, saved-only map publication and exact paused checkpoint verified by real CLI; native strict public rendering and exact held/resumed X11 screenshots verified; template/ghost projection policy and large-map performance remain. |
| M7 | Multiple imported maps per place, forward links/shortcuts, pin and map removal safely updates links, undo restores. | Reference for core atlas via cross-record journey. Native map linking, Locate/Open and player-safe link visibility pending. |
| M8 | Explicit session visits distinct from moving party and revealing knowledge; pin/beat links and history from both ends. | Partial: v13 session-owned explicit visits and beat plans, historical fixed location + composite pin provenance, ordered visit actions, GM lookups/backlinks, movement/knowledge/Presenter isolation, legacy preservation, undo/reopen/copy verified in `session_places_are_explicit_ordered_historical_and_persistent`; native editing and connected-session UI open. |
| M9 | Accepted map state and independent identities/assets survive moved package, reject future/corrupt fixtures without changing active state. | Reference: creature-token/asset and cross-record journeys. New features need round trips. |
| M10 | Large map/coverage/preview bounded performance, renderer hit testing and gestures. | Partial: focused bounded geometry regression exists. Define representative image/object fixture, timing/memory evidence, native interaction and projector rendering without private objects. |

## Phase D — Player-safe Presenter and projector

[Player presentation](player-presentation.md) defines Live/Next, checkpoint,
overlay, and isolation behavior. No private campaign aggregate may be sent to the
player renderer even if a display widget hides it.

| ID | Requirement | Current status; acceptance to record |
| --- | --- | --- |
| D1 | Allowlisted explicit player projections for NPCs, locations, factions, items, story threads, inventory, maps, and scene assets; public identity/knowledge separate from temporary presence. | Partial: GM-selected NPC/location/faction cards and inventory verified by `selected_npc_projects_only_public_fields_without_editing_campaign` and `selected_locations_factions_and_inventory_project_only_public_fields`. Saved player-safe map frames now use fresh redacted opaque rasters and explicit generic markers with no GM identities; Known-only directory selection and ID-free allowlisted public entries verified by `persistent_knowledge_directories_are_saved_only_and_never_reexpose_revocations`; scene/relationship/presence projections need equivalent canaries. Story-thread/item catalog previously private; only deliberately authored public details can publish. |
| D2 | Start/Play, Pause, stage Next, single-step Resume validation/publication, discard staged changes, Stop/window close equivalent. No private GM navigation or unsaved edit changes Live. | Partial: persisted headless playback, exact Live while paused, explicit atomic Resume/Discard and no implicit publication; verified real CLI journeys. Native window close and map/presence composition remain. |
| D3 | Checkpoint persists last Live, staged Next, open/active tabs, pause, framing and scroll, overlays, accumulated time; Play restores, deliberate New Presentation resets; crash restores last committed state; reopen campaign does not open player window automatically. | Partial: headless v10 checkpoint restores owned Live/Next/pause/time after process restart; storage rollback, exact held image and timer tests pass. Presenter tabs, framing, overlays, heartbeat, and real crash/window recovery remain. |
| D4 | Public changes already displayed refresh only after save; private changes and unrelated records do not switch/refresh Live. Paused public edits affect Next only. | Partial: saved-only changes refresh selected public frames; paused changes affect Next only, private edits and unsaved authoring do not publish. Verified for existing card kinds and selected maps, including relevant saved changes only and failing raster save rollback; v15 saved membership refresh and conservative re-exposure on Play/Resume verified; expand for presence/spotlight. |
| D5 | Base view, temporary spotlight/card, NPC presence strip (known/unknown, present/speaking/absent), placement; unknown uses neutral silhouette, speaker cue not color-only; clearing card preserves base/presence. | Open. Test layers and redaction, unknown speaking, reveal separate from presence, native two-window screenshots and readable markers. |
| D6 | Noninteractive available views hint is player-safe, about four seconds, automatic on base change/resume only, show/dismiss cues, paused requests wait. | Open. Test deterministic clock/fixture events; GUI observation before/after fade. |
| D7 | Independent local player window, monitor choice/projector, GM Presenter single Live/Next preview, separate mode/tab state, no GM controls on output. | Partial native: independent player window, real core Play/Stage/Pause/Resume/Stop, single Live/Next toggle, OS close and recovery verified. Map raster and marker rendering verified; physical second-monitor placement, portrait rendering, separate GM/Presenter mode tabs and remaining composition still open. |

## Phase E — Native workspace and platform feasibility

| ID | Requirement and source | Current status; acceptance to record |
| --- | --- | --- |
| E1 | Named GM layouts, movable tabs and resizable splits, persisted panes/selection/scroll/camera/filter, save-as/new/revert and unsaved switch choice. [App shell](ui-ux.md#app-shell) | Partial: typed native workspace state/actions, saved vs working named arrangements, v11 checkpoint and legacy semantic import verified by real CLI; Rune typed tab strip/split input, named layouts and persisted reopen now verified; cross-pane drag docking, full per-pane editors and legacy geometry parity pending. |
| E2 | Back/Forward by visited destinations per campaign/window/mode; reopen closed tabs, skip invalid records, clear forward branch on new visits, no edit rollback. Recently closed list with platform shortcuts. [Workspace](ui-ux.md#workspace-tabs-and-windows) | Partial: typed core Back/Forward, recent closed, stable tab/pane identities, unavailable targets, branch semantics and Presenter isolation verified. Rune focus/reorder/close/reopen/Back/Forward interaction verified; complete sidebar/keyboard/position restoration remains. |
| E3 | Top bar search, layout switcher, sidebar modes and shortcut routing (text editors keep their own shortcuts), record directories and global commands, settings and keyboard help. [UI/UX](ui-ux.md) | Open target. Screenshots and actual search/keyboard/layout workflows; native components may differ but semantics preserved. |
| E4 | Native rich editor, map canvas and workspace performance/behavior, including representative content. [Rune feasibility](headless-core-plan.md#rune-feasibility-gates) | Partial: native map drag, zoom/pan, camera persistence and public raster renderer verified; asynchronous host/decode verified; representative large-map performance remains. B9, M10, E1/E2 are explicit cutover gates, not merely successful compilation. |
| E5 | Native dialogs/menus/file associations, accessibility, independent windows and packaging across supported platforms. [Rune feasibility](headless-core-plan.md#rune-feasibility-gates) | Open. Exercise file dialogs and associations with synthetic folders, keyboard navigation/IME, projector monitor handling and package launch; name OSes actually verified and report unsupported or untested targets. |
| E6 | Retire React/Tauri only after verified functional parity and compatibility, no data loss. Owner migration decision. | Open. Match all confirmed rows with passing evidence or owner-approved deferral and test old package copies in replacement; retain reference until that gate. |

## Decisions and deferred concepts

Do not silently convert a brainstorm or prototype into an approved requirement.

- **Player knowledge and reveal:** [D2](product-readiness/decisions.md#d2--what-does-known-to-players-mean-and-when-does-content-become-player-visible)
  and [map visibility](map-requirements.md#8-visibility-fog-and-presentation-safety).
  Distinguish the persistent fact that the party knows a record, explicitly
  revealed fields, temporary on-screen state, safe link metadata, and hidden
  object/fog policy. Decide before directories and map publication are finalized.
- **Relationship ownership/archive:** Owner approved archive by default, preserving
  historical links, with separate explicitly confirmed permanent deletion. Readiness
  D3 directional ownership/availability and archive lifecycle core are implemented; native controls and wider relationship authoring remain to be verified.
- **Recovery:** D4 and Turso gate; consistent backup/restore and crash policy
  required, while the exact retention and durable history scope remain questions.
- **Editor parity:** D5 is covered by the owner's current full-parity direction;
  editor technology and compatible native implementation still need a feasibility
  proof. D1 session persistence is already implemented. D6 now has explicit
  Live/Next/checkpoint requirements from owner; small placement/UI choices can
  be routine, substantial scope concessions need owner approval.
- **Tactical semantics:** [Map decisions](map-requirements.md#12-decisions-to-review-in-manageable-groups):
  first-slice geometry is proven only for documented rules. Attack-area coverage,
  multi-cell anchors, boundaries, cross-map movement, and fog interactions
  should be resolved in their relevant slices. Movement budgets, walls/pathfinding,
  elevation, initiative and HP/combat rules need explicit scope and acceptance.
- **Bestiary:** Protected campaign-local creature definitions/instances exist;
  shared provider/import/PDF synchronization, conflicts and NPC-from-creature
  conversion require their own scope and journeys.
- **Puzzles:** In eventual product scope, but [explicitly deferred pending plugin
  design](map-requirements.md#13-puzzles-are-deferred). Ask owner about approved
  plugin architecture/runtime/package/storage and sandbox; do not choose it
  silently or make it a prerequisite for independent map work.
- **Other concepts:** Crafting, loot automation, optional media/provider cues,
  multi-system field sets, item-to-inventory automation and player companion
  navigation have proposed/deferred behavior in feature docs and
  [brainstorm](brainstorm-doc.md). Confirm scope before claiming implementation
  or excluding a confirmed feature. A working local projector does not imply a
  networked player companion or support for attaching to another host.

## Evidence log

Record each meaningful slice with IDs, commit, command and actual exit code/test
count, synthetic fixture location/type, manual GUI/platform evidence, independent
review findings and disposition, remaining limitations. Keep the log updated
after verification; do not infer a pass from a test name or another checkout.

| Slice | Current run evidence |
| --- | --- |
| Baseline | At `393a7ba`, Rust 1.100.1: `cargo test --workspace --locked --test journeys` exited 0; 21 passed, 0 failed. |
| Standalone core relocation (f8773e3) | All-features workspace tests exit 0 (71 core, 21 journeys, 3 CLI unit = 95 passed); format and Clippy with denied warnings exit 0; legacy frontend `pnpm lint` exit 0. Independent review verified all 13 moved files byte-identical and adapter paths resolve. Legacy full Tauri test exit 101: missing system GLib/GTK/WebKit development packages in this environment, not a Rust core failure. No production campaign touched. |
| Development diagnostics (d55d8c4) | Feature-specific integration tests exit 0 (2 passed), targeted Clippy exit 0 with denied warnings; explicit default-feature attempt to build `campaign-debug` refused as expected (exit 101, required feature). Cargo metadata shows no default features and diagnostic target requires `development-diagnostics`. Independent review found no blocking issues. |
| Selected player-safe cards (42ce8b2) | All-features workspace tests exit 0 (71 core, 22 journeys, 3 CLI unit, 2 diagnostics = 98 passed), format and denied-warning Clippy exit 0. Independent review found no issue with allowlists or read-only behavior. Fixtures prove exact payloads, private canaries, strict input validation, asset resolution after moving package, state/history unchanged. No item/thread publication introduced. |
| Standalone media conversion (9bd29bb) | Exact prior conversion and six tests moved into `campaign-media`, plus one public base64-boundary test. Isolated workspace (current committed core + media slice) all-features tests exit 0: 105 passed, format and denied-warning Clippy exit 0. Focused tests 7 passed, legacy lint and dependency metadata exit 0. Independent review confirmed conversion and resource limits unchanged. Native import/CLI wiring pending. |
| Persisted Presenter (cdb8e90) | Full all-features workspace exit 0: 111 tests (75 core, 24 journeys, 3 CLI, 2 diagnostics, 7 media). Denied-warning Clippy, format and diff checks exit 0. Independent review and post-fix re-review found no actionable issues. v10 checkpoint transaction, v9 and legacy adapter compatibility, exact paused image, strict selection parsing, elapsed time, saved-only public refresh and isolated revision/history verified. GUI, map/presence/hints/tabs/framing/heartbeat pending. |
| First native Rune proof (fbcb91d) | Pinned native build, tests (3 passed), denied-warning Clippy, upstream pin check and headless script exit 0; exact public tree and private exclusion verified. Independent review passed. Actual virtual Linux desktop: selected/edited/applied synthetic NPC, draft unaffected preview, separate player window rendered only public card, OS close removed player window and retained GM. CPU renderer fallback. See [visual evidence](rune-native-feasibility.md#first-bounded-proof-results); not production checkpoint/monitor/docking/editor parity. |
| Verified Save Copy (3a04c43) | Default public journeys exit 0 (25); final compact all-features workspace exit 0 (83 core, 25 journeys, 3 CLI, 2 diagnostics, 8 media = 121, including one concurrent media test). Denied-warning Clippy/format/diff/legacy metadata and frontend lint exit 0. Independent review identified raw legacy JSON references omitted by typed roundtrip; fixed with schema inventory and raw-only asset regression, re-reviewed. v1–v10 copied without migration, checkpoint-only assets verified, corrupt/missing rejected, no overwrite, source state/history unchanged. Linux verified; macOS/Windows and abrupt power-loss recovery pending. |
| Typed image preparation (0e04753) | `asset.prepareImage` public query, actual synthetic PNG→WebP dimensions, EXIF orientation, byte-identical still WebP reuse, invalid/extra inputs, no campaign or saved-file mutation, map save/reopen. Full all-features exit 0 (122 tests); post-review strengthened orientation/saved-file assertions and focused media/journey/format/strict Clippy rerun exit 0. Legacy locked dependency metadata verified. Native file import UX remains. |
| Player-safe raster preparation (a7e1d69) | Focused media suite 17 passed, denied-warning Clippy, formatting and diff checks exit 0. Independent review found and resolved WebP container dimensions/metadata extent/ambiguity, EXIF coordinate mismatch and transparency hint issues. Tests compare exact redacted bytes for different concealed sources, edge-straddling pixels, actual transparent/opaque WebP, malformed/dimension/orientation rejection; no original fallback. Authoritative map state/Presenter integration and large-map/native performance pending. |
| Native campaign lifecycle and Presenter (531c49a) | Default and development feature builds, 7 tests per configuration, denied-warning Clippy, pin checker and full headless interaction verifier exit 0. Native X11 pointer/keyboard tests passed: real synthetic package New/Open/Save, saved edit during Pause keeps held player frame, single GM preview toggle, Resume updates public-only window, standard system close commits Stop and independent CLI reopen confirms held checkpoint/live null. Dirty Save/Discard/Cancel, unknown future-frame safe Stop/reset, default fixture exclusion verified. Independent review and final visual evidence passed; path-based file inputs, async RPC, real monitor selection and full authoring UI still pending. |
| Native GM workspace state (17372e2) | All-features exit 0 (99 core, 28 journeys, 3 CLI, 2 diagnostics, 17 media =149), denied-warning Clippy, format, legacy metadata, pnpm lint and diff checks exit 0. Independent review found strict wire/identity and detached active-focus issues; fixed and rechecked. Real CLI validates named layouts, tab/split navigation and positions, independent revision/no-op/rollback, immediate checkpoint without dirty authoring or Presenter changes, unavailable-record history, v11 compatibility, verified copy and raw legacy workspace preservation. Native rendering/docking and unsupported old popout geometry remain. |
| Retained desktop frontend baseline | `pnpm test` exit 0 (63 passed), `pnpm build` exit 0 (existing bundler size/directive warnings), `pnpm lint` exit 0. Native Tauri build remains gated by missing system GLib/GTK/WebKit development libraries; no claim of legacy GUI execution. |
| Fog and player-safe map presentation (0baadbb) | v12 all-features workspace exit 0: 160 tests (107 core, 30 journeys, 18 media, 3 CLI, 2 diagnostics); denied-warning Clippy, formatting, pnpm lint and diff checks exit 0. Independent review found stale legacy snapshot overwrite/visibility echo and incomplete persisted raster validation; resolved and rechecked. Real CLI verifies full conceal, partial reveal, independent markers, exact allowlist, saved-only refresh, Pause/Resume/reopen/moved copy, rollback, stale/no-op/undo, v1–v12 compatibility. Generated player raster is opaque clean lossless WebP; checkpoint load revalidates actual dimensions/metadata/opacity. Native map rendering and per-template/ghost visibility pending. |
| Native GM workspace UI (96c9988) | Default and dev-fixture builds, 8 tests each, strict Clippy, pin check, both workspace and lifecycle/Presenter scripted GUI verifiers exit 0. Actual native X11 pointer split/resize/focus, ordinary reopen and independent CLI readback persisted ratio 0.6071428657/focus; tab drag reorder persisted, named layout dirty switch, draft guard, recent/back/forward and Presenter independence verified. Independent review and screenshot inspection passed. See [workspace proof](rune-native-feasibility.md); complete cross-pane docking, view-position rendering, full editors, compact controls and async transport remain. |
| Atomic first campaign save (1f092be) | Full all-features workspace exit 0: 164 tests (110 core, 31 journeys, 18 media, 3 CLI, 2 diagnostics); default journey suite 31/31, strict Clippy, format, pnpm lint, diff exit 0. Independent review passed. Private same-filesystem staging, actual reopen verification, atomic no-replace publish, reacquire/verify adoption, deterministic destination/competing lock/edit races, prepublish failure leaves draft unchanged and retryable. Postpublish adoption failure returns `published_not_adopted` with `publishedPath`, never deletes published package. Power-loss/abrupt staging recovery and macOS/Windows execution remain. |
| Session places and historical visits (449bc01) | v13 all-features workspace exit 0: 171 tests (116 core, 32 journeys, 18 media, 3 CLI, 2 diagnostics); strict Clippy, format, focused new journey, pnpm lint and diff checks exit 0. Independent review found required-nullable schema and legacy preflight issues; fixed and rechecked. Real CLI tests explicit visits/order/correction/removal and beat place, old omission preservation, exact same-ID pins on separate maps, historical relink/removal, saved reopen/moved copy, active Presenter/map/knowledge/workspace isolation and token movement creates no visit. v12 fixture removes new fields; legacy sessions preserved, native-only Save As rejected before directory creation. Native session editor pending. |

| Private generic map annotations | v14 all-features workspace exit 0: 179 tests (123 core, 33 journeys, 18 media, 3 CLI, 2 diagnostics); strict Clippy, format, pnpm lint and diff checks exit 0. Independent review found incorrect nested update test shape; corrected and reran full checks. Generic private circle/sector geometry preview, persisted edit/remove, no-op, undo, actual v13 missing-field migration, backup v1–v14, legacy retention, no publication through Presenter verified. Native drawing tools pending. |

| Native map workflow | Default and all-feature native tests 18/18 each, strict all-target Clippy, native default build, map verifier, independent verify-headless.sh and verify-workspace.sh regressions, legacy pnpm lint and diff checks exit 0. Independent review identified camera checkpoint rejection/reset and strict public WebP validation issues; fixed and re-reviewed. Actual isolated X11 pointer ghost and confirmed move, unchanged pre-commit saved position, saved move and undo semantics, camera zoom 1.25 persisted and restored by fresh ordinary GUI launch. Held paused player raster remains dark in concealed half, resumed shows explicitly revealed region and marker; only independently validated redacted pixels rendered. See [native map evidence](rune-native-feasibility.md#native-map--redacted-presenter-increment); full import/authoring remains pending; the later async milestone moves the measured 1.0–1.5 s stage/save/resume calls off the UI thread. |

| Persistent party knowledge and directories | v15 all-features workspace exit 0: 186 tests (129 core, 34 journeys, 18 media, 3 CLI, 2 diagnostics); strict Clippy, format, pnpm lint and diff checks exit 0. Actual v14 missing-table fixture, retained legacy membership and location classifications, v1–v15 backup compatibility; real CLI verifies explicit classification/history, known-only directories with allowlisted ID-free public entries, selected-card non-reveal, saved-only refresh, held Pause, Discard/Resume and stopped-reopen revocation, moved copy. Independent review identified strict invalid location classification regression; rejected invalid input before protecting accepted classification and added no-change canary. Native controls and presence pending. |

| Directional GM record connections | Full all-features workspace exit 0: 194 tests (136 core, 35 journeys, 18 media, 3 CLI, 2 diagnostics); no schema bump. Bounded, deterministic authored direction and exact composite context, 512-byte UTF-8 display summary with truncation flags, count and 1 MiB page budget, exact IDs and unavailable retained historical references. Real CLI verifies discovery, pagination, rename, deleted map/pin and item references, undo/redo, save/reopen, no dossier bodies or mutation. Archive/delete lifecycle and native connected-record UI pending. |

| Archive-first record lifecycle | v16 all-features workspace exit 0: 205 tests (145 core, 37 journeys, 18 media, 3 CLI, 2 diagnostics); default journeys 37/37, strict default/all-feature Clippy, format, pnpm lint and diff checks exit 0; independent review passed. Exact kind-qualified active/archive status, no-op/stale/read-only guards, historic backlinks and retained placements, explicit delete preview/confirmation, compound operational cleanup and undo/redo, missing targets, v15 default-table migration, legacy archive write rejection, save/reopen and verified copy. Real CLI lifecycle and Presenter journeys cover saved-only card/directory/map suppression, historical held marker after prior placement removal, active Pause retains exact Live, Discard/Resume and stopped reopen revalidate before new exposure, direct deleted selection blanks. Independent review flagged unconfirmed compatibility aliases and stale historical map re-exposure; corrected. Legacy destructive snapshot saves now atomically invalidate held map checkpoints by actual removed kind/ID (including equal-count replacements), with trigger rollback and missing-source orphan marker suppression regression. Native lifecycle controls pending. |

| Native asynchronous host (bae1f2c) | Default and all-feature native tests 29/29 each, strict Clippy and both builds passed; all four real-time GUI verifiers (lifecycle/Presenter, workspace, map, worker) exit 0. Actual X11 delayed Save held acknowledgement for two seconds; Stop immediately closed visible native player output, then exactly one authoritative Stop followed Save with no late publication. Independent CLI readback verified committed description and stopped checkpoint. Synthetic real-host proxy covers delayed Play, missing Save/refresh acknowledgement, unsupported switch acknowledgement, read-only reconciliation without retry. Independent review fixed structured errors including publishedPath, sticky Stop reconciliation and stale semantic guards; final re-review passed. See [worker evidence](rune-native-feasibility.md). Full large-map memory/performance, long-operation cancellation and reopen UX remain. |

Standard checks from repo root:

```sh
cargo test --workspace --locked --test journeys
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

While retaining the reference app, run targeted legacy adapter/desktop checks for
changes touching that boundary. Record native target checks and screenshots
separately. The final cutover gate is the checklist reconciled with passing
evidence, not the number of implemented methods.
