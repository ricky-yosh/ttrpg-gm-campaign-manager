# Native Rust migration checklist

See the [requirements-by-requirements status report](native-parity-requirements-status.md) for current bounded evidence and remaining cutover gates.

**Authority:** Owner-approved product decisions in
[the decision register](product-readiness/decisions.md) define scope. The
[native requirements audit](native-requirements-audit.md) is the detailed
evidence register. This checklist retains the exact requirement IDs and a
concise status for each full requirement group; focused proof of one slice does
not mean the entire row passes. The complete prior checklist and chronological
receipts are preserved in the
[historical checklist through PR #1](history/migration-checklist-through-pr1.md).

The current target is standalone Rust/Turso, typed JSON-RPC and a general CLI,
shared image preparation, and pinned native Rune. Preserve the React/Tauri app
and original campaign packages until parity and compatibility are verified.
Use synthetic packages or verified copies for tests; never use an only copy of
original data.

## Status meanings

- **Verified bounded** — the domain audit records the specific tested slice;
  the full row may still have a gap.
- **Partial** — implementation exists, but the stated requirement lacks complete
  behavior or acceptance evidence.
- **Open** — target implementation or acceptance evidence is missing, or an
  owner decision is needed.
- **Deferred** — explicitly outside approved current work; not silently treated
  as complete.
- **Not testable** — requires physical hardware, an owner-provided package copy,
  or another external prerequisite.

For detailed evidence and exact residual work, follow the linked domain audit.
Proof reports remain in `docs/native-*-proof.md`; the archive preserves
historical receipt detail and earlier references.

## Phase A — Standalone backend, CLI, and package continuity

| ID | Requirement and source | Current status |
| --- | --- | --- |
| A1 | Standalone UI-independent core, shared typed commands for CLI/GUI, no source under the legacy shell. [Architecture](headless-core-plan.md#proposed-architecture) | **Verified bounded** — shared core/general host boundaries are in place; legacy compatibility and final cutover evidence remain. [Core/storage audit](audit-core-storage.md) |
| A2 | Create/open/inspect/save/close/switch; revisions; preserve unsaved and saved state on rejected edits, failed open, or busy package. [Lifecycle](headless-acceptance-map.md#1-campaign-lifecycle-new-open-inspect-save-switch) | **Verified bounded** — synthetic lifecycle and locking journeys pass; actual owner-copy acceptance remains. [Core/storage audit](audit-core-storage.md) |
| A3 | Portable package with `campaign.sqlite` and immutable hashed assets; previous database versions readable, future versions rejected, migration preserves records. [Storage](backend-architecture.md#campaign-folder-and-image-storage-v1-decision), [Turso gate](headless-core-plan.md#turso-storage-gate) | **Verified bounded** — synthetic compatibility matrix covers schema versions 1–30; migration occurs only on explicit write. [Core/storage audit](audit-core-storage.md) |
| A4 | Verified consistent Save Copy/backup/restore, failure rollback, crash and initial-save recovery; safe asset cleanup considering history/checkpoints. [Storage](backend-architecture.md#campaign-folder-and-image-storage-v1-decision) | **Partial** — Save Copy, atomic first save, and bounded accepted-state recovery are verified; explicit local [NPC name/description](native-npc-text-recovery-proof.md), [one private NPC note leaf](native-npc-note-leaf-recovery-proof.md), [Location/Faction dossier text and parent](native-dossier-recovery-proof.md), [typed Item metadata/property buffers](native-item-recovery-proof.md), [literal Session Quick Capture](native-session-quick-capture-recovery-proof.md), [typed Session metadata recovery](native-session-metadata-recovery-proof.md), [one exact existing Session beat title](native-session-beat-title-recovery-proof.md), [one exact literal Session note leaf across all four sections](native-session-note-leaf-recovery-proof.md#typed-recovery-for-all-four-session-note-sections), [one existing private Session Places visit note with source/detached provenance](native-session-places-note-recovery-proof.md), [one literal GM-only Thread player reminder](native-thread-player-reminder-recovery-proof.md), and [one private Thread note leaf across either section](native-thread-note-leaf-recovery-proof.md) rehydration now have exact synthetic evidence; other specialized/staged unapplied editor rehydration, power-loss guarantees, broad abandoned-stage cleanup, and some size limits remain. [Core/storage audit](audit-core-storage.md) |
| A5 | Typed discoverable actions, JSON-RPC stdio framing, structured errors, stale-revision checks, meaningful exit status, one writer per open package. [Contract](headless-core-plan.md#contract-to-design-before-expanding-features) | **Verified bounded** — the 142-method schema catalog and a fresh 398 actual successful replies were validated on the rebuilt parity host; the historical 137-method consumer mismatch was corrected. Structured errors, revision/locking and local framing are verified. Optional compact GM-only response views preserve full-default callers; see [compact loading evidence](native-compact-loading-proof.md). Broader product parity and release gates remain. [Core/storage audit](audit-core-storage.md) · [RPC and packaging audit](audit-rpc-packaging.md) |
| A6 | General application CLI exposes all application capabilities without simulating clicks; separate diagnostics CLI only under default-off development feature, controlled failure and synthetic fixtures, absent in shipped builds. [Migration direction](headless-core-plan.md) | **Partial** — general CLI and default-off synthetic diagnostics are implemented; full product/UI parity and current release artifact qualification remain. [RPC and packaging audit](audit-rpc-packaging.md) |
| A7 | Undo/redo at semantic edit boundaries, no-op/rejection safety, separate navigation/presentation history. [History](backend-architecture.md#undo-and-redo) | **Verified bounded** — owner-approved session-only campaign history is implemented; UI grouping is verified by feature and remains incomplete across all workflows. [Core/storage audit](audit-core-storage.md) |

## Phase B — Records and GM preparation/run/review

| ID | Requirement and source | Current status |
| --- | --- | --- |
| B1 | NPC identity/dossier, editable rich notes, public description and distinct banner/portrait/token art, GM reference/statblock (D&D 5.5e), stable links. [NPC design](npc-presentation-design.md), [data model](data-model.md#statblock-field-sets) | **Partial** — dossier, private/public boundaries, supported reference fields, [bounded repeatable private descriptive traits](native-npc-private-traits-proof.md), and artwork drafts have evidence; complete rich-note and broader field-set authoring remain (not derived rules). [Records audit](audit-records.md) |
| B2 | Location hierarchy/tree, parent-cycle prevention, breadcrumbs, maps-of/appears-on, private/public dossier and contextual associations. [Locations](locations.md) | **Partial** — hierarchy, dossier and typed map navigation are verified in bounded paths; [exact contextual child creation](native-location-child-proof.md) and [bounded scoped GM map thumbnails](native-compact-loading-proof.md#narrow-private-map-thumbnail-reads) have synthetic acceptance; broader tree/context flows remain. [Records audit](audit-records.md) |
| B3 | Faction basics and stable NPC affiliation, plus hierarchy, chart/member/ally/rival relationships and visibility. [Factions](factions.md) | **Partial** — canonical membership, directed links, private banner, [bounded GM-only direct sub-faction navigation](native-direct-subfactions-proof.md), [read-only canonical parent hierarchy outline](native-faction-hierarchy-outline-proof.md) and bounded public summaries are verified; legacy chart/subgroups and full editor parity remain. [Records audit](audit-records.md) |
| B4 | Shared party inventory; validated quantities/gold, public notes; draft/save/cancel; player-safe live/paused view. [Inventory](inventory.md) | **Verified bounded** — native inventory authoring and saved-only/paused output have exact evidence; catalog awards, transfers, and individual inventories remain outside confirmed scope. [Records audit](audit-records.md) |
| B5 | Item catalog with stable typed custom field definitions, choice order, unset/zero/false distinction, draft and delete semantics, search/sort/column preferences, no unintended inventory award. [Items](items.md) | **Partial** — catalog and item pages have focused evidence, including the [combined actual catalog workflow](native-item-catalog-aggregate-proof.md); broader specialized lifecycle/comparison coverage remains. [Records audit](audit-records.md) |
| B6 | Story thread title/origin/status, public/private separation, rich notes, links and status-grouped directory. [Story threads](story-threads.md) | **Partial** — typed thread pages, private/public rules, origins and directory are verified in bounded flows; complete rich editing and integration coverage remain. [Records audit](audit-records.md) |
| B7 | Game sessions: metadata, upcoming/previous, four note documents, ordered beats and status, stable references, quick capture, draft/cancel, persisted review history. [Sessions](sessions.md) | **Partial** — persistence, beats, references and exact private [accepted beat read detail](native-session-beat-read-proof.md) and [exact private beat note-leaf recovery](native-session-beat-note-leaf-recovery-proof.md) and [existing private historical visit-note recovery](native-session-places-note-recovery-proof.md) and [exact Read/Edit checkpoint admission](native-session-mode-guard-proof.md) are verified in focused paths; complete specialized authoring and migration parity remain. [Records audit](audit-records.md) |
| B8 | Explicit stable-ID/kind links, computed backlinks, graceful missing targets, rename resolution, archive/delete lifecycle. [Data model](data-model.md), [owner lifecycle decision](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions) | **Partial** — generic links, archive-first lifecycle, and private note mentions/backlinks have focused evidence; broad backlink browsing and cross-feature parity remain. [Records audit](audit-records.md) |
| B9 | Rich notes preserve Plate document data (including images, columns, captions, unknown nodes); native editable equivalent, selection/clipboard/IME/undo, no lossy conversion. [Visual notes](data-model.md#visual-notes-and-document-format) | **Partial** — structural editing, clipboard fragments, range operations, [continuous canonical root paragraphs](native-continuous-rich-note-proof.md), [bounded nested column runs](native-continuous-column-notes-proof.md), [recognized nested column insertion](native-nested-column-insertion-proof.md), [explicit same-column range operations](native-note-column-range-proof.md), [one additional exact nested-column range level](native-note-nested-column-range-proof.md), [bounded single-H2 continuous editing](native-h2-continuous-proof.md), [bounded canonical H1/H3 and literal single-line clipboard guard](native-h1-h3-continuous-proof.md), [mixed canonical paragraphs and quotes](native-mixed-body-continuous-proof.md), and [exact image and column width controls](native-note-width-proof.md), and [loss-aware optional HTML clipboard export for explicit canonical rich-range Copy/Cut](native-rich-range-html-proof.md) have focused proof; cross-column selection, arbitrary nested block editing and broader IME/interoperability remain. [Records audit](audit-records.md), [UX/workspace audit](audit-ux-workspace.md) |
| B10 | Image import and conversion: content sniffing, still PNG/JPEG/WebP, size/pixel/decoder limits, orientation and alpha, WebP reuse, no recompression on save, nonblocking prep, one accepted undoable edit. [Image import](image-import.md) | **Partial** — shared media preparation and bounded native jobs are verified; full artwork/note/beat integration and performance across all paths remain. [Records audit](audit-records.md) |

## Phase C — Maps, exploration and tactics

| ID | Requirement and source | Current status |
| --- | --- | --- |
| M1–M2 | Normalized coordinates, two-point calibration and units, non-square images, None/Square/both Hex grids, deterministic snapping, independent visibility/snap, straight/equal/alternating/hex distances. [Map requirements](map-requirements.md) | **Partial** — core geometry and bounded visual controls are verified; [read-only multi-point ruler](native-ruler-multipoint-proof.md) has exact snapped Square alternating-distance GUI evidence; full GUI integration, comprehensive workflows, and performance budgets remain. [Atlas audit](audit-atlas.md) |
| M3–M4 | Stable NPC and individual creatures from reusable protected definition, placements independent of identity, ghost path preview/cancel/commit; one undo per move, no stale commit. [Map requirements](map-requirements.md) | **Partial** — definitions, instances, markers, neutral drag confirmation, and [selected GM-only marker metadata/provenance](native-selected-marker-preview-proof.md) have bounded evidence; full token rendering, multi-waypoint editing, and complete authoring paths remain. [Atlas audit](audit-atlas.md) |
| M5 | Attack-area geometry aids (cone/circle etc.), resize/rotate, temporary vs retained, invalid bounds. [Map requirements](map-requirements.md#6-attack-area-templates) | **Partial** — headless private circle/sector geometry and bounded native generic private artwork outline authoring (explicit Preview/Confirm/Cancel, retained edit/remove/Undo, pixel size/rotation/opening controls and held privacy) are verified; direct visual handles and broader owner-selected calibrated/anchor/publication semantics remain. Map requirements confirm visualization, not hit/damage adjudication. [Atlas audit](audit-atlas.md) |
| M6 | Independent fog and object visibility (pins/enemies/templates/ghosts); explicit publication with no private fields; pause holds old frame. [Map requirements](map-requirements.md#8-visibility-fog-and-presentation-safety) | **Partial** — bounded fog, object visibility, saved-only public projections and [explicit native public map title/clear](native-map-public-title-proof.md) are verified; broader editor and visual coverage remains. [Atlas audit](audit-atlas.md), [projector audit](audit-projector.md) |
| M7 | Multiple imported maps per place, forward links/shortcuts, pin and map removal safely updates links, undo restores. [Map requirements](map-requirements.md) | **Partial** — map import, placement, linked location flows, and cleanup have evidence; [bounded selected Location pin preview and exact Open/Back position retention](native-map-selected-location-proof.md) and [bounded ordinary authoring choosers with exact late IDs and dynamic AT-SPI registration](native-map-authoring-pager-proof.md) passed; [dedicated native archive/restore/permanent map deletion, reference cleanup and session-only Undo/Redo](native-map-record-lifecycle-proof.md) also passed; full resizable dossier side-pane remains. [Atlas audit](audit-atlas.md) |
| M8 | Explicit session visits distinct from moving party and revealing knowledge; pin/beat links and history from both ends. [Sessions](sessions.md), [map requirements](map-requirements.md) | **Partial** — explicit visits and historical provenance are implemented; [Session-side Locate](native-session-locate-proof.md) passed focused current-pair verification; broader UI coverage remains. [Atlas audit](audit-atlas.md) |
| M9 | Accepted map state and independent identities/assets survive moved package, reject future/corrupt fixtures without changing active state. [Map requirements](map-requirements.md) | **Verified bounded** — synthetic migration, import, copy, and failure-atomicity journeys pass; owner-provided copied-package acceptance remains. [Atlas audit](audit-atlas.md), [Core/storage audit](audit-core-storage.md) |
| M10 | Large map/coverage/preview bounded performance, renderer hit testing and gestures. [Map requirements](map-requirements.md) | **Partial** — synthetic and virtual-X11 observations exist; [compact registry responses](native-compact-loading-proof.md) remove repeated inline map artwork from routine native loading; [immutable typed URL sharing](native-shared-image-url-proof.md) removes duplicate saved-snapshot String allocations (46.25% lower observed median synthetic headless Open RSS/HWM). Current optimized latency/FPS/memory budgets on representative Linux hardware are not established. [Atlas audit](audit-atlas.md) |

## Phase D — Player-safe Presenter and projector

| ID | Requirement and source | Current status |
| --- | --- | --- |
| D1 | Allowlisted explicit player projections for NPCs, locations, factions, items, story threads, inventory, maps, and scene assets; public identity/knowledge separate from temporary presence. [Player presentation](player-presentation.md) | **Partial** — allowlists and bounded projections/privacy canaries, [Faction and Location public directory links](native-public-directory-links-proof.md) and [saved public map title eligibility](native-map-public-title-proof.md) are verified; broader integrated coverage remains. [Projector audit](audit-projector.md) |
| D2 | Start/Play, Pause, stage Next, single-step Resume validation/publication, discard staged changes, Stop/window close equivalent. No private GM navigation or unsaved edit changes Live. [Player presentation](player-presentation.md#live-next-and-pause) | **Partial** — operations and held-frame behavior are verified separately; one combined current journey for discard, New, OS close, multi-tab and fullscreen remains. [Projector audit](audit-projector.md) |
| D3 | Checkpoint persists last Live, staged Next, open/active tabs, pause, framing and scroll, overlays, accumulated time; Play restores, deliberate New Presentation resets; crash restores last committed state; reopen campaign does not open player window automatically. [Player presentation](player-presentation.md#presentation-session) | **Partial** — bounded saved checkpoint and stopped/null reopen are verified; full current combined tabs/framing/scroll/timer and unexpected-close matrix remains. [Projector audit](audit-projector.md) |
| D4 | Public changes already displayed refresh only after save; private changes and unrelated records do not switch/refresh Live. Paused public edits affect Next only. [Player presentation](player-presentation.md#presentation-safety) | **Verified bounded** — saved-only refresh, paused staging and private-field canaries pass; other Presenter integration rows remain partial. [Projector audit](audit-projector.md) |
| D5 | Base view, temporary spotlight/card, NPC presence strip (known/unknown, present/speaking/absent), placement; unknown uses neutral silhouette, speaker cue not color-only; clearing card preserves base/presence. [Player presentation](player-presentation.md) | **Verified bounded** — composition, presence, explicit Clear, and approved note-image spotlight are verified; physical readability and full integration remain. [Projector audit](audit-projector.md) |
| D6 | Noninteractive available views hint is player-safe, about four seconds, automatic on base change/resume only, show/dismiss cues, paused requests wait. [Player presentation](player-presentation.md) | **Verified bounded** — sampled fade/hint behavior passes; physical-distance readability remains untested. [Projector audit](audit-projector.md) |
| D7 | Independent local player window, monitor choice/projector, GM Presenter single Live/Next preview, separate mode/tab state, no GM controls on output. [Player presentation](player-presentation.md) | **Partial** — independent windows/modes and acknowledged automatic Play/Stop (including guarded dirty Play and actual OS-close return) are verified in bounded cases; full sidebar/visual status parity and physical fullscreen acceptance remain. [Automatic Presenter modes](native-presenter-auto-mode-proof.md) · [Projector audit](audit-projector.md), [UX/workspace audit](audit-ux-workspace.md) |

## Phase E — Native workspace and platform feasibility

| ID | Requirement and source | Current status |
| --- | --- | --- |
| E1 | Named GM layouts, movable tabs and resizable splits, persisted panes/selection/scroll/camera/filter, save-as/new/revert and unsaved switch choice. [Workspace](ui-ux.md) | **Partial** — docking, layouts, pane roles, [keyboard split focus retention](native-keyboard-split-retention-proof.md), [release-only held pointer resize](native-split-pointer-release-proof.md), [heartbeat workspace action guard](native-workspace-heartbeat-guard-proof.md) and many saved positions have actual input evidence; specialized/focused view-position and full multi-level geometry coverage remain. [UX/workspace audit](audit-ux-workspace.md) |
| E2 | Back/Forward by visited destinations per campaign/window/mode; reopen closed tabs, skip invalid records, clear forward branch on new visits, no edit rollback. Recently closed list with platform shortcuts. [Workspace](ui-ux.md#workspace-tabs-and-windows) | **Partial** — semantic navigation, exact pickable GM and Presenter recent tabs, remembered positions and guarded draft navigation are verified in bounded cases; broader specialized and additional-window restoration remain. [Recent GM tabs](native-recent-gm-tabs-proof.md) · [UX/workspace audit](audit-ux-workspace.md) |
| E3 | Top bar search, layout switcher, sidebar modes and shortcut routing (text editors keep their own shortcuts), record directories and global commands, settings and keyboard help. [UI/UX](ui-ux.md) | **Partial** — search, layout, mode, settings and keyboard slices and [complete narrow/wide GM sidebar directory journey](native-sidebar-directory-proof.md#complete-v7-actual-journey) are verified; other shell integration and broader palette behavior remain. [UX/workspace audit](audit-ux-workspace.md) |
| E4 | Native rich editor, map canvas and workspace performance/behavior, including representative content. [Rune feasibility](headless-core-plan.md#rune-feasibility-gates) | **Partial** — actual input/rendering proofs cover bounded maps and rich editing; complete editor fidelity and performance budget evidence remain. [UX/workspace audit](audit-ux-workspace.md), [Atlas audit](audit-atlas.md) |
| E5 | Native dialogs/menus/file associations, accessibility, independent windows and packaging across supported platforms. [Rune feasibility](headless-core-plan.md#rune-feasibility-gates) | **Partial** — Linux dialog/window and bounded accessibility checks exist; physical hardware, full accessibility, install/association and final distribution review remain. Windows/macOS are later platforms. [UX/workspace audit](audit-ux-workspace.md), [RPC/packaging audit](audit-rpc-packaging.md) |
| E6 | Retire React/Tauri only after verified functional parity and compatibility, no data loss. [Owner migration direction](headless-core-plan.md) | **Open cutover gate** — preserve the legacy application and campaign data until all approved requirements and representative copied-package compatibility have current acceptance evidence. [Requirements audit](native-requirements-audit.md) |

## Owner decisions, deferrals, and release gates

- **Archive-first lifecycle:** archive by default and preserve historical links;
  permanent deletion requires explicit confirmation. See the
  [decision register](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions)
  and [record audits](audit-records.md). This policy is not a release deferral.
- **Other owner-approved behavior:** canonical faction membership and directed
  organization links; explicit per-link public visibility; separate private
  faction banner and GM-only NPC dossier crop; one draft with Save/Discard/Cancel;
  private clickable note mentions with computed GM-only backlinks; and explicitly
  previewed/confirmed temporary note-image spotlight. See the
  [approved relationship, publication, and puzzle boundaries](product-readiness/decisions.md#owner-approved-relationship-publication-and-puzzle-boundaries)
  and [current migration decisions](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions).
- **Recovery and history:** automatic crash-recovery snapshots are separate from
  Save; Undo/Redo is session-only. [Bounded explicit NPC text rehydration](native-npc-text-recovery-proof.md) and [dossier rehydration](native-dossier-recovery-proof.md) pass; complete specialized UI draft rehydration and power-loss
  guarantees remain open. See the [decision register](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions)
  and [core/storage audit](audit-core-storage.md).
- **Puzzle runtime:** approved boundaries are GM-operated ephemeral TypeScript/web
  mini-games, without campaign database access, and safe read-only projector
  output. Runtime, packaging, isolation, and authoring remain deferred pending
  owner review; no arbitrary plugin execution or player input is approved.
  See [feasibility research](puzzle-runtime-feasibility.md) and the
  [decision register](product-readiness/decisions.md#owner-approved-relationship-publication-and-puzzle-boundaries).
- **Linux is the first release target.** Windows/macOS acceptance follows later;
  do not imply their builds or packaging have been qualified. See the
  [platform decision](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions).
- **External acceptance:** physical Linux projector/multi-monitor/mixed-DPI
  qualification and representative owner campaign compatibility using verified
  copies are **not testable here**. Never modify an only copy of owner data.
- **Distribution:** focused current optimized private-X11 qualification passed;
  broader optimized release artifact qualification,
  third-party dependency/source/notice review, install/update/file-association
  policy and redistribution approval remain separate from feature tests and the
  Apache-2.0 application license. See [Linux distribution](linux-native-distribution.md)
  and [final candidate notice review](linux-final-candidate-notice-review.md).
- **Latest parity-branch verification reported:** the bounded
  [mixed paragraph/quote continuous editor](native-mixed-body-continuous-proof.md)
  passed 595 native all-feature tests (two intentional opt-in ignores), all
  eight focused tests, locked default-off build, format and strict Clippy;
  the headless workspace passed 327 all-feature tests (including 70 actual
  public CLI journeys), format and strict Clippy. Its exact pinned synthetic
  X11 pair passed the cross-block native clipboard/style/history, explicit
  owner Apply/Save, complete raw and held Player journey. Prior scoped proofs
  include [NPC private note leaf recovery](native-npc-note-leaf-recovery-proof.md),
  [Thread private note leaf recovery](native-thread-note-leaf-recovery-proof.md),
  [selected map marker metadata](native-selected-marker-preview-proof.md), and
  [Linux directory accessibility correction](native-directory-a11y-diagnostic.md).
  The subsequent [Read/Edit root identity correction](native-note-mode-root-keys-proof.md)
  passed 596 native all-feature tests (two ignores), 327 headless tests,
  both strict Clippy/format checks and the same actual mixed journey, with
  the exact prior warning absent. The earlier clean mixed product also
  passed all six selected registered cases.
  The subsequent [private descriptive Traits editor](native-npc-private-traits-proof.md)
  passed 604 native all-feature tests (two ignores), 327 headless tests,
  both strict Clippy/format checks and the actual duplicate-row, Cancel,
  exact Apply/Save, held Player and fresh reopen journey.
  The subsequent [private Session beat note-leaf recovery](native-session-beat-note-leaf-recovery-proof.md)
  passed 615 native all-feature tests (two ignores), all 11 focused cases,
  native formatting/strict Clippy/default-off build, 327 headless tests
  with formatting/strict Clippy, and the detached local
  restore, explicit Cancel and separate Save journey on an exact pair.
  The subsequent [direct sub-faction navigation](native-direct-subfactions-proof.md)
  passed 618 native all-feature tests (two ignores), 327 headless tests,
  both format/strict Clippy checks and the exact two-page, duplicate-name,
  archived-read-only and held-Player physical click journey.
  The subsequent [ordinary map-authoring pager and AT-SPI correction](native-map-authoring-pager-proof.md)
  passed 622 native all-feature tests (two ignores), 12 focused tests, the
  standalone 16-test adapter suite, 327 headless tests, locked default-off
  build and both format/strict Clippy checks. Its final exact-pair pager,
  directory-tree and tab-position actual GUI checks all exited zero.
  The subsequent [existing private Session Places visit-note recovery](native-session-places-note-recovery-proof.md)
  passed 629 native all-feature tests (two ignores), seven focused tests,
  332 headless tests, both format/strict Clippy checks and a locked default-off
  build. The exact combined actual private-X11 source crash, detached B
  provenance, local note Restore/Cancel and separate Save journey passed.
  The subsequent [loss-aware rich-range HTML export](native-rich-range-html-proof.md)
  passed 631 native all-feature tests (two ignores), and both actual Copy/Cut
  journeys on an exact pair. The [workspace checkpoint feedback](native-workspace-heartbeat-guard-proof.md#feedback-for-a-stale-workspace-action)
  passed 633 native tests (two ignores), 332 headless tests, both strict
  Clippy/format checks, the native build and real held-heartbeat guard.
  [Map lifecycle acceptance](native-map-record-lifecycle-proof.md) passed
  separately and again as a registered case on that newer pair, with exact
  archive, restore, delete confirmation, session-only history and held output.
  The [canonical faction hierarchy outline](native-faction-hierarchy-outline-proof.md)
  passed 633 native tests (two ignored), focused root/direct paging and a
  registered exact-pair synthetic case. The
  [local layout-name checkpoint correction](native-workspace-heartbeat-guard-proof.md#local-layout-name-input-during-the-exact-checkpoint)
  passed 635 native tests (two ignored), 332 headless tests, both strict
  Clippy/format checks and the exact real held-heartbeat journey.
  These are independently verified isolated product slices; on combined
  source `a568047` both format checks pass, and a [new clean optimized
  stage](native-a568047-optimized-stage-proof.md) completed with packaged
  synthetic startup and schema qualification. Exact combined-source
  locked checks passed 639 native tests (two ignored), 332 headless tests,
  both format/strict Clippy checks and a separate pinned development-only
  fixture build. The full actual combined GUI registry remains a separate
  gate.
  The subsequent [sticky Stop/map image scope correction](native-image-jobs-proof.md#sticky-stop-and-the-exact-unrelated-map-image-owner)
  passed 641 native tests (two ignored), 332 root tests, both strict
  format/Clippy checks, a locked build and all seven actual image-job modes.
  The unchanged optimized host validated 397 actual successful CLI results
  against all 142 advertised schemas in a fresh run.
  The subsequent [typed Session note-leaf recovery](native-session-note-leaf-recovery-proof.md#typed-recovery-for-all-four-session-note-sections)
  passed 651 native tests (two ignored), 19 focused cases, 332 headless
  tests, both strict format/Clippy checks and a locked default-off build.
  The exact registered Where-left-off, Preparation, What happened and
  Player summary local rehydration/Cancel/separate Save journeys passed.
  The subsequent [release-only pointer split resize](native-split-pointer-release-proof.md)
  passed 652 native tests (two ignored), 332 headless tests, both strict
  format/Clippy checks and locked default-off/fixture builds. Two full
  deliberate slow-held actual workspace journeys passed on identical
  fixture binaries, and the actual keyboard split regression passed.
  The subsequent [explicit map public title and clear](native-map-public-title-proof.md)
  passed 656 native tests (two ignored), four focused cases, 332 headless
  tests, both strict format/Clippy checks and a locked default-off build.
  The exact actual title/clear Apply, separate Save, held Next/Resume,
  public-link eligibility and fresh raw journey passed.
  The subsequent [bounded GM sidebar directory integration](native-sidebar-directory-proof.md)
  passed 658 native tests (two ignored), 332 headless tests, both strict
  format/Clippy checks and a locked default-off build. Existing actual
  sidebar and first Save cases passed; the new short-window proof
  exposed all directory and roster controls and opened the last NPC
  exactly once; the complete v7 narrow/wide, dirty-draft, fallback and fresh-readback journey subsequently passed independent review.
  The subsequent [typed Session metadata recovery](native-session-metadata-recovery-proof.md) passed 673 native tests (two ignored), 332 headless tests, both strict format/Clippy checks and a locked default-off build. The actual independent detached Cancel/Save and corrected Apply/Save paths passed, including exact five-snapshot retention and unchanged source.
  The subsequent [Session Read/Edit checkpoint admission](native-session-mode-guard-proof.md) passed all seven focused checks, 680 native tests (two ignored), 332 headless tests, strict format/Clippy checks, locked default-off build and the full exact v3 actual recovery journey on the corrected product pair.
  The [complete frozen 22671de registry](native-22671de-final-aggregate-audit.md)
  observed all 133 cases (126 pass, seven fail), with seven separately
  passing corrected targeted retests; it is not a whole-current pass. Earlier frozen
  aggregates remain nonpassing (107 cases: 101 pass; 110 cases: 103 pass;
  [113 cases: 104 pass](native-regression-dispositions.md#separately-frozen-7387368-113-case-registry--in-progress-targeted-dispositions);
  [119 original cases: 109 pass](native-regression-dispositions.md#separately-frozen-81298de-119-case-registry--completed-original-run)).
  Targeted corrected witnesses do not change those original outcomes.
  The latest completed clean optimized stage is product
  [7d31314](native-7d31314-optimized-stage-proof.md), with packaged CLI/GUI
  startup, 397 actual schema-validated results across all 142 contracts, exact separate development profiles and the synthetic compact-loading benchmark. The [new complete exact 133-case registry](native-7d31314-final-aggregate-audit.md) recorded 129 direct passes and four original failures, each separately corrected and passing. The strict aggregate remains nonpassing. The earlier
  [10787c1](native-10787c1-optimized-stage-proof.md) is historical. The earlier combined
  [a568047 stage](native-a568047-optimized-stage-proof.md) retains its
  separate evidence. The previous immutable
  product [81298de passed all 29 focused cases](native-81298de-optimized-stage-proof.md).
  A first stage stopped at its disk reserve safeguard; the separate clean retry
  built successfully, validated 400 actual CLI outputs against all 142 schemas,
  and completed focused qualification. The later mixed editor and Traits
  changes are included in the newer clean build; full grouped optimized
  acceptance remains ongoing. The [large aggregate
  transport fix](native-large-aggregate-transport-proof.md) verifies valid
  image-bearing campaigns beyond the former 128 MiB response limit. None
  of these checks establishes all parity or release gates complete.

The dedicated `rust/macos-port` branch implements the cloud-verifiable Mac
platform boundaries without changing the campaign data format or legacy app:
strict bundle sibling resolution, guarded document ingress, Primary Save and
Mac Close routing, mixed-scale topology/placement and observed system power
invalidation, native build/staging and CI configuration. Linux source and
rendered boundary verification includes 699 native/332 root tests, exact
optimized stage and complete **138-case** frozen registry (133 direct passes,
five failures all separately corrected and passing on exact original pairs;
strict aggregate remains nonpassing), distinct from historical candidate
registry and not native Mac qualification. See the
[macOS engineering build](native-macos-preparation.md) for the build and
remaining physical/owner-copy gates. Full working Mac build, actual AX/IME,
Finder sheet/document delivery, Retina/projector/mirror/Spaces/hotplug and
independently backed-up owner package acceptance remain open; no Tauri
retirement or distribution authorization follows.

Do not retire the reference app, alter original campaign data, or claim release
readiness from a focused test or virtual display. Update the detailed domain
audit when an implementation slice changes a status.
