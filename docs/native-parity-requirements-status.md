# Native Rust migration — requirements status and cutover boundaries

**Evidence boundary.** The underlying requirements assessment is pinned to committed
`22671de5f3e28ce58dd4b616777c0f3f9c82a3ce` and the subsequent native identity-only
product correction `0969955668b40812117d6674ca92355999087c49`. The
[requirements checklist](rust-migration-checklist.md) and its domain audits
remain authoritative for exact narrower proof scope. **Verified bounded** is
not a claim of universal parity or release approval; **Partial** means an
implemented slice exists but the requirement has remaining coverage,
functionality, or qualification; **Open** means the cutover claim is blocked.
No original owner data was accessed; the evidence below comes from separately
pinned synthetic verification, not unqualified owner packages.

## Candidate evidence and limits

- The prior 22671de source milestone recorded **680 native tests
  passed (two opt-in ignores), 332 root all-feature tests including 70 public
  CLI journeys**, strict formatting/Clippy and a locked default-off build.
  Seven focused Session mode checks and the exact v3 actual recovery journey
  passed. See [mode guard proof](native-session-mode-guard-proof.md).
- [Sidebar v7](native-sidebar-directory-proof.md#complete-v7-actual-journey)
  passed actual narrow/wide input for 26 genuinely visible and focusable
  controls, one exact last-NPC open, nine position-only acknowledgements,
  explicit dirty Cancel and retained text, hidden toolbar fallback, width
  drag, 178 paired RPCs, unchanged held Player pixels/tree and raw fresh reopen.
  The [Session metadata proof](native-session-metadata-recovery-proof.md)
  separately qualified exact typed local fields, detached Cancel/Save and
  corrected Apply/Save, bounded five-snapshot retention and unchanged source.
  The mode guard correction ensures the visible Read/Edit controls agree
  with actual checkpoint admission. These are focused exact-pair results.
- [22671de optimized stage](native-22671de-optimized-stage-proof.md) is the
  completed clean locked/offline default-off Linux x86_64 engineering stage:
  packaged CLI synthetic Save/Close/reopen, actual X11 writer lock and exact
  sibling host trace, ignored development fixture, **398 valid actual replies /
  142 schemas**, and an exact synthetic compact-loading benchmark. The 11-map
  package's full open/inspect reply was 142,757,379 bytes versus 2,132 compact;
  map reply was 142,756,134 versus 1,341. One open was 806.77 ms versus 87.33 ms;
  warm inspection 480.61 ms versus 0.09 ms and map lookup 495.45 ms versus 0.12 ms.
  These are synthetic measurements, not representative hardware qualification.
- The [frozen exact 133-case aggregate](native-22671de-final-aggregate-audit.md)
  completed 126 pass, seven fail, all separately corrected and passed on the
  indicated pinned pairs. It is **not** a clean aggregate. The Search replacement
  moved from replay to actual release input, so the current registry has
  106 ordinary release, 25 debug-replay and two development-fixture cases.
- The later `0969955` product changes eight observed dynamic Rune interactive
  identity scopes without changing owner or mutator contracts. Eight focused
  tests, 688 native tests (two opt-in ignores), 332 headless tests including
  70 CLI journeys, all strict format/Clippy checks and a locked default-off
  native build passed. The first missing accepted lifecycle fixture was fixed
  and reverified. [Focused rendered identity evidence](native-0969955-identity-focused-audit.md)
  records seven passing cases and two separate corrected passing retests,
  with no falsely upgraded aggregate. The [clean optimized stage at 7d31314](native-7d31314-optimized-stage-proof.md)
  passed all ten stage/build/qualification markers, including new release,
  debug and fixture binaries, packaged synthetic startup, exact sibling
  host and 397 actual validated results across all 142 schemas. New synthetic
  benchmark: open/inspect 142,757,382 vs 2,135 bytes, map list 142,756,134 vs
  1,341 bytes; open 944.92 vs 72.87 ms, warm inspect 501.52 vs 0.06 ms, warm
  map list 504.67 vs 0.04 ms. The [complete exact 133-case registry](native-7d31314-final-aggregate-audit.md)
  recorded 129 direct passes, four failed originals and four separately
  passing corrected retests on the same binary profiles. All seven prior
  failures passed directly; all 889 captured logs had no targeted identity
  diagnostics (some subprocess stderr is not retained). The strict original
  aggregate is nonpassing; no physical qualification is implied.

## A — Core, CLI and package continuity

| ID | Status | Verified evidence / remaining scope |
|---|---|---|
| A1 | Verified bounded | Standalone UI-free Rust core/Turso, typed CLI host, shared media, pinned independent Rune GUI; preserve legacy adapter/reference pending E6. [Architecture](headless-core-plan.md), [core audit](audit-core-storage.md). |
| A2 | Verified bounded | Synthetic create/open/inspect/Save/Close/switch, exact revisions, rejected changes, one writer and busy lock, atomic first Save. Owner-package copies still external. [Core audit](audit-core-storage.md), [combined first Save](native-combined-first-save-proof.md). |
| A3 | Verified bounded | Portable SQLite and managed asset packages, synthetic readable v1–30, future rejection, explicit-write migrations, verified copy. Representative owner copy/readback including assets and workspace not established. [Core audit](audit-core-storage.md). |
| A4 | Partial | Verified detached copy and accepted-vs-unapplied crash snapshots, explicit discovery, restoration and no replay. Narrow UI rehydration: NPC text/one note leaf, dossier, typed Item, Session Quick Capture/metadata/beat title/beat leaf/all four note sections/one existing visit note, Thread reminder/leaf. Other structural/mixed/staged/image local drafts, broad abandoned-stage/asset cleanup and power-loss durability remain. [Recovery](native-unapplied-recovery-proof.md), [metadata](native-session-metadata-recovery-proof.md), [beat note](native-session-beat-note-leaf-recovery-proof.md), [all four sections](native-session-note-leaf-recovery-proof.md), [places](native-session-places-note-recovery-proof.md), [core audit](audit-core-storage.md). |
| A5 | Verified bounded | Strict 142-method input/output schemas and 397 actual successful CLI replies on exact 7d31314 optimized host, errors/revisions/stdio/locked ownership and private compact response views. Ordered local state journal, explicit owned host restart/cursor reconciliation, pure image operation status/cancel; no automatic mutation replay. Exact aggregate qualification remains distinct. [RPC audit](audit-rpc-packaging.md), [compact loading](native-compact-loading-proof.md), [restart](native-host-restart-proof.md). |
| A6 | Partial | General CLI exposes core capabilities; dev diagnostics/fixture default-off and excluded from optimized engineering stage. Whole product parity and final distribution/installation/current artifact remain open. [RPC audit](audit-rpc-packaging.md), [7d31314 stage](native-7d31314-optimized-stage-proof.md). |
| A7 | Verified bounded | Semantic campaign history, no-op/rejection and independent workspace/Presenter histories. Owner selected session-only Undo/Redo; full interaction grouping across arbitrary mixed edits remains partial. [Core audit](audit-core-storage.md). |

## B — Record authoring and GM session workflows

| ID | Status | Verified evidence / remaining scope |
|---|---|---|
| B1 | Partial | NPC exact dossier, identity/links, tagged manually entered reference fields, bounded repeatable private descriptive Traits, separate banner/portrait/token/GM focal point and private/public boundaries. Broader variable named reference groups and complete rich editor remain; no derived gameplay, custom/alternate rules scope. [NPC proof](native-npc-dossier-page-proof.md), [Traits](native-npc-private-traits-proof.md), [records audit](audit-records.md). |
| B2 | Partial | Location exact hierarchy, parent guard, breadcrumbs, contextual child creation, knowledge, association, maps-of/appears-on, exact Open/Locate, thumbnails. Wider tree/context/large previews and complete native integration remain. [Hierarchy](native-hierarchy-navigation-proof.md), [child](native-location-child-proof.md), [atlas navigation](native-location-atlas-navigation-proof.md). |
| B3 | Partial | Canonical NPC faction affiliations (computed members), independently directed hierarchy/ally/rival, private GM banner, direct sub-factions and read-only canonical parent outline, explicit public summaries. Additional independent prototype subgroup/reporting chart requires an owner decision rather than duplicate membership schema. [Canonical faction](native-faction-current-v30-proof.md), [sub-factions](native-direct-subfactions-proof.md), [outline](native-faction-hierarchy-outline-proof.md), [scope](audit-requirement-scope.md). |
| B4 | Verified bounded | Party inventory whole gold, positive whole quantities, public notes, local Edit/Cancel and one accepted Apply, explicit Save, Pause held and Resume/Undo behavior. Awards/transfers/individual inventory not confirmed scope. [Inventory proof](native-inventory-page-proof.md). |
| B5 | Partial | Exact Item catalog and typed reusable properties, unset/zero/false, choices, search/sort/preferences, independent private/public card and explicit reveal, connected sessions. Wider lifecycle/comparison acceptance remains; no automatic inventory award. [Combined catalog](native-item-catalog-aggregate-proof.md), [Item page](native-item-page-proof.md), [connected sessions](native-item-connected-sessions-proof.md). |
| B6 | Partial | Story thread metadata/origin/status grouping, private notes and separate explicit public card, stable links, typed local reminder/note-leaf recovery. Full rich authoring/integrated coverage remains. [Thread page](native-thread-page-proof.md), [story directory](native-story-directory-proof.md), [records audit](audit-records.md). |
| B7 | Partial | Saved Session metadata, title/number/date/upcoming/previous, all four private authored note documents (player summary not auto-published), ordered beats/status/notes/media, stable composite links, explicit capture and visits/places, read detail and exact local metadata/beat/note/visit recovery. Latest mode admission and v3 actual recovery qualify focused workflow. Arbitrary mixed or structural recovery/complete specialized authoring remain; direct Session recap projector contract and puzzle execution are not approved by persistence. [Beats](native-session-beats-proof.md), [read detail](native-session-beat-read-proof.md), [metadata](native-session-metadata-recovery-proof.md), [mode guard](native-session-mode-guard-proof.md). |
| B8 | Partial | Exact typed IDs/labels, historical archive-first and explicitly confirmed permanent deletion, computed references/backlinks, private mentions. 611f7d5 proves mention reselect/remove/Undo/Apply/Save without altering sibling raw note or held output; broader generic backlink browsing and arbitrary mention repositioning still partial. [Relationships](native-relationship-proof.md), [mentions](native-private-mentions-v29-proof.md). |
| B9 | Partial — major parity gate | Lossless Plate raw preservation, bounded nodes/columns/images/captions/widths/marks, explicit range/fragment editing, reviewed Cut and optional loss-aware HTML export, continuous canonical root/nested/H1–H3 and mixed paragraph/quote runs. Full direct arbitrary nested/list/mark and cross-column selection, clipboard interoperability beyond proven subset, physical IME, coherent broader history and representative long-note performance unqualified. Opaque preservation is not complete visual editing. [Mixed](native-mixed-body-continuous-proof.md), [rich structure](native-rich-structure-proof.md), [range HTML](native-rich-range-html-proof.md), [UX audit](audit-ux-workspace.md). |
| B10 | Partial | Shared bounded still PNG/JPEG/WebP media, managed portable assets, no recompress on Save, bounded native map/Scene jobs and private dossier/note/beat image authoring. Broader nonblocking artwork/note jobs and representative import/resource performance remain. [Image jobs](native-image-jobs-proof.md), [note images](native-note-images-proof.md), [beat images](native-beat-images-proof.md). |

## M — Maps, exploration and visual tabletop tools

| ID | Status | Verified evidence / remaining scope |
|---|---|---|
| M1 | Partial | Core normalized non-square coordinates, calibration/unit/grid modes and native bounded display controls. Wider actual grid/calibration workflows, both Hex orientations and representative scale acceptance remain. [Atlas audit](audit-atlas.md), [display tools](native-map-display-tools-proof.md). |
| M2 | Partial | Deterministic snapping and distance/query geometry, native read-only multi-point ruler exact Square alternating example. Wider visual/gesture workflow and budgets remain. [Ruler](native-ruler-multipoint-proof.md), [atlas audit](audit-atlas.md). |
| M3 | Partial | Stable NPC and protected local creature definitions/independent instances, placement identity and private selected marker information. Full token artwork/visual rendering and representative density remain. [Creature markers](native-creature-markers-proof.md), [selected marker](native-selected-marker-preview-proof.md). |
| M4 | Partial | Neutral local drag/preview/cancel/commit, persistent exact placement and history. Broader generic multi-waypoint editor and complete stale/gesture interaction acceptance remain. [Atlas audit](audit-atlas.md). |
| M5 | Partial | Private generic geometric circle/sector and decorative outline placement, explicit Preview/Confirm/Cancel, retained edit/remove/Undo, visual size/rotation/opening controls. Direct visual handles and additional owner-selected anchoring/calibration/publication semantics remain; no hit/damage adjudication. [Decorative outlines](native-private-decorative-outlines-proof.md). |
| M6 | Partial | Independent fog/object visibility and saved-only public projection, held frames, explicit public map title/clear with link eligibility and exact raw readback. Wider display/visibility UI coverage remains; no implicit publication of private art/coordinates. [Map display](native-map-display-tools-proof.md), [public title](native-map-public-title-proof.md). |
| M7 | Partial | Multiple maps, compound location/pin, exact linked navigation, bounded dynamic chooser paging, map archive/restore/confirmed deletion with reference cleanup and Undo. Full resizable selected dossier pane remains. Replacing populated artwork with different dimensions/aspect is an unresolved owner policy, not implicit coordinate migration. [Map pager](native-map-authoring-pager-proof.md), [lifecycle](native-map-record-lifecycle-proof.md), [selected location](native-map-selected-location-proof.md). |
| M8 | Partial | Explicit visits and plans, historical fixed location/composite pin/beat provenance, exact separate Locate, no implicit knowledge or movement, existing visit-note recovery. Broader UI coverage remains. [Session places](native-session-navigation-proof.md), [Locate](native-session-locate-proof.md), [visit recovery](native-session-places-note-recovery-proof.md). |
| M9 | Verified bounded | Synthetic package movement/copy/migration, independent asset/record identity and failed-open atomicity. Representative backed-up owner package still external. [Atlas audit](audit-atlas.md), [core audit](audit-core-storage.md). |
| M10 | Partial | Large synthetic atlas and virtual-X11 measurements, compact registry responses and immutable shared URL storage reduce overhead; no sustained representative hardware latency/FPS/memory budget; exact 7d31314 synthetic compact/full benchmark is verified, but not representative hardware qualification. [Large atlas](native-large-atlas-x11-proof.md), [compact loading](native-compact-loading-proof.md), [shared image URL](native-shared-image-url-proof.md). |

## D — Player-safe Presenter

| ID | Status | Verified evidence / remaining scope |
|---|---|---|
| D1 | Partial | Explicit saved safe cards/maps/Scene/inventory, known-only directories, Item and Thread separately authored/revealed, noninteractive Faction/Location directory relationship summaries and public map title eligibility. Characters intentionally link-free. Remaining broad integrated coverage, not a missing public-directory link implementation. [Directory links](native-public-directory-links-proof.md), [map title](native-map-public-title-proof.md), [projector audit](audit-projector.md). |
| D2 | Partial | Independent Play/Pause/Next/Resume/Discard/Stop, worker-safe sticky local Stop and actual held/private isolation, OS-close slice. One current combined journey spanning New/Discard/multi-tab/fullscreen/close remains. [Auto modes](native-presenter-auto-mode-proof.md), [worker](native-worker-preview-proof.md). |
| D3 | Partial | Durable checkpoint including Live/Next/layers, independent tabs/framing/scroll/elapsed, stopped/null reopen and explicit Play; bounded timer and crash checks. Current combined restoration/close/timer matrix and physical output remain. [Projector audit](audit-projector.md), [hint fade](native-hint-fade-proof.md), [spotlight](native-note-spotlight-v30-proof.md). |
| D4 | Verified bounded | Save-only public refresh and paused Next, private/unrelated edits do not implicitly publish, held exact frame and revocation guards verified in multiple slices. Full combined current acceptance still required. [Player links](native-player-links-proof.md), [map title](native-map-public-title-proof.md). |
| D5 | Verified bounded | Base/spotlight/presence, known/unknown speaker cues, explicit temporary saved note image preview/confirm/Clear with no permanent Scene. Physical readability/integration not qualified. [Spotlight](native-note-spotlight-v30-proof.md), [projector audit](audit-projector.md). |
| D6 | Verified bounded | Safe noninteractive hint fade/show-dismiss/Pause/Resume with clock checkpoints. Physical distance/readability not qualified. [Hint fade](native-hint-fade-proof.md). |
| D7 | Partial | Independent Player and GM Presenter modes, monitor-choice virtual X11 proof, independent history/sidebar and automatic acknowledged Play/Stop with OS-close return. Physical projector/monitor selection, mixed DPI/hotplug/placement loss/Wayland and broader visual polish remain. [Auto modes](native-presenter-auto-mode-proof.md), [shell modes](native-shell-modes-proof.md), [physical gate](native-physical-qualification.md). |

## E — Native workspace, usability and platform release

| ID | Status | Verified evidence / remaining scope |
|---|---|---|
| E1 | Partial | Named layouts, draggable tabs/docking, scoped camera/scroll/record positions, guarded Save/Discard/Cancel, keyboard split focus and exact release-only pointer resize. Full specialized/multilevel panes and geometry remain. [Docking](native-docking-proof.md), [split release](native-split-pointer-release-proof.md), [positions](native-record-editor-view-positions-proof.md). |
| E2 | Partial | Exact independent GM/Presenter Back/Forward, pickable recent tabs, skip unavailable, branch/history separate from Undo, scoped heartbeat reopen. Additional GM workspace windows and broader per-window restoration not yet established. [Recent tabs](native-recent-gm-tabs-proof.md), [UX audit](audit-ux-workspace.md). |
| E3 | Partial | Global search/pagination, layouts/commands/settings/help and shortcut routing, complete actual sidebar v7 narrow/wide directory navigation and fallback. Wider integrated shell/visual/palette acceptance remains. [Sidebar v7](native-sidebar-directory-proof.md#complete-v7-actual-journey), [palette](native-command-palette-proof.md), [search paging](native-search-pagination-proof.md). |
| E4 | Partial | Bounded real native rich editor/map/workspace interactions; representative rich/media/large-map performance and fuller visual editing remain (B9/M10). [UX audit](audit-ux-workspace.md), [atlas audit](audit-atlas.md). |
| E5 | Partial | Linux real GTK/portal dialogs, private virtual X11/A11y, actual distinct windows and historical clean optimized stage. Physical Linux display/Wayland/screen-reader/IME, installation/association/menu/signing/update/distribution remain external. Windows/macOS are later platforms. [Accessibility](native-accessibility-baseline.md), [picker](native-file-picker-proof.md), [Linux distribution](linux-native-distribution.md). |
| E6 | Open cutover gate | Keep original campaigns and React/Tauri behavioral reference until approved requirements (or explicit owner-approved deferrals), current exact aggregate/build acceptance and copied-package compatibility are verified. No retirement, shipping or public release claim now. [Cutover readiness](native-cutover-readiness.md). |

## Owner and external gates

- **Settled owner scope:** Linux first, Windows/macOS later; Apache-2.0
  application license; archive-first identities and explicit permanent
  delete; canonical faction membership (friendly/enemy is not membership),
  directed organization links; separately authored Item/Thread public
  cards, explicit saved per-link authorization; one unsaved draft with
  explicit disposition; bounded automatic private recovery separate from
  Save and session-only history; private exact mentions and temporary
  reviewed saved note-image spotlight. See
  [decision register](product-readiness/decisions.md#current-migration-decisions-and-open-owner-questions).
- **Open owner decisions:** puzzle runtime/packaging/isolation and authored
  controls; approved high-level scope is ephemeral GM-operated TS/web
  mini-games without campaign DB access, safe read-only projector visuals,
  no player input or arbitrary execution. [Research](puzzle-runtime-feasibility.md).
  Decide whether/how to expand the canonical faction outline to the historical
  reporting/subgroup chart without duplicating membership, and what to do
  when replacing populated map artwork with different aspect/dimensions.
  Do not infer broader mechanics, external bestiary/import, crafting,
  network/companion, alternate/custom field sets, or direct public Session
  recap from a prototype or brainstorm; see [scope audit](audit-requirement-scope.md).
- **Owner package acceptance:** need representative verified backed-up copies
  only; test exact open, read, Save Copy/portable movement, raw identities,
  managed assets, workspace and Presenter checkpoint reopen, ensure original
  remains unchanged. Synthetic v1–30 compatibility is useful but insufficient.
- **Physical Linux acceptance:** actual second monitor/projector and
  fullscreen placement, mixed DPI/hotplug/placement loss, physical
  readability, representative GPU/driver sustained workloads, Wayland,
  keyboard/IME/dialogs/accessibility. Private virtual X11 does not satisfy
  this. macOS/Windows explicitly later; no qualification implied.
- **Distribution acceptance:** final current exact optimized/registry and
  notice/source availability/compiled and embedded asset/system dependency
  attribution review, unresolved upstream root/wrapper notice candidates
  and MPL source obligations, install/MIME association/update/signing
  policy and redistribution authorization. Apache-2.0 project license does
  not establish third-party clearance; [notice triage](linux-notice-triage.md)
  and [candidate notice review](linux-final-candidate-notice-review.md)
  are evidence of review, not legal or distribution approval.

The exact local Linux engineering candidate and separate full-registry
reports above are complete. These establish bounded technical evidence,
not full functional equivalence, a strict all-pass run, owner-package
compatibility or release authorization. Earlier negative reports and narrow
successful follow-ups remain distinguishable. See [cutover readiness](native-cutover-readiness.md)
for the local engineering artifact and release boundaries.
