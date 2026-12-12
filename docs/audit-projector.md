# Native player presentation and privacy audit

Scope: [Player Presentation](player-presentation.md), [UI/UX](ui-ux.md),
[NPC design](npc-presentation-design.md), the approved [publication decisions](product-readiness/decisions.md)
and migration checklist D1–D7. This is an evidence matrix, not Linux
release qualification. PASS means only the named synthetic slice; FAIL means
incomplete product acceptance (including partial implementation), NOT-TESTABLE
means a missing external prerequisite, and DEFERRED means an approved deferral
or proposal rather than an accepted requirement. Earlier proofs are explicitly
historical; they do not certify a changed executable.

## Requirements matrix

| Requirement | Implementation and evidence | Assessment |
|---|---|---|
| D1 — independent, read-only, allowlisted player canvas; no GM controls, private records, notes, identifiers or raw image paths | Core `campaign/presenter.rs` closed `PublicFrame`, owned frozen projection and transparent nullable Live; `presenter_layers.rs` closed `PublicComposition`. Native `client.rs` strict public DTOs, `state.rs` PlayerWindow and `main.rs::player_view` consume only accepted public content, not raw campaign state. `public_composition_and_directory_wire_reject_private_or_nested_shapes` rejects unexpected fields. Current exact broad player-links/public-cards/map-fog/presenter-layers/scene-editor PASS. | PASS bounded public DTO/rendering and synthetic negative canaries. Not a generic OS isolation or arbitrary third-party plugin security guarantee. |
| D1 — selected NPC/location/faction, known-only directories, inventory, item/thread and saved scene cues | Saved record-specific projections; item/thread default private with independent public fields; Scene optional authored public title, not private label. CLI `persistent_knowledge_directories_are_saved_only_and_never_reexpose_revocations`, `explicit_item_thread_public_cards_are_saved_only_and_revocation_cannot_reexpose_held_text`. Current public-cards and scene-editor PASS. | PASS bounded explicit projections and durable revocation. No automatic publication from linking or editing. |
| D1 — explicit public relationships and location-to-map links | [Player link proof](native-player-links-proof.md); per-edge authorization, private by default, persisted and revalidated. CLI `explicitly_revealed_player_links_are_saved_exact_and_never_resurrected`; current exact player-links PASS. | PASS selected faction/location base card summaries; FAIL full directory relationship/map-link presentation described in Player Presentation. Directory and spotlight intentionally omit link metadata, and must not fall back to private links. |
| D1/C — redacted map/fog, generic independently public markers, framing | Fresh public raster and typed public markers; `player_map_fog_visibility_and_frozen_checkpoint_are_private_and_persistent`. Current exact map-fog PASS. See separate atlas audit for authoring and visual tools. | PASS bounded synthetic public output; no private camera/ghosts, actor labels or unpublished artwork should leak. Current map-display acceptance is tracked separately; original broad failure is not erased. |
| D2 — Play, Pause, Next, Resume, Discard, Stop and OS close; no implicit GM publications | Typed state machine; `presentation_live_next_checkpoint_restore_is_saved_only_and_player_safe`; `presenter_tabs_viewports_are_saved_only_independent_and_frozen_with_exact_resume`; native explicit buttons `discard-next` and `new-presentation`. Current exact presenter-layers/host-restart/worker PASS; direct exact spotlight journey below verifies Pause, Next, Resume and Stop with untouched held pixels. Historic actual OS close and delayed-host Stop ([long deadline](native-long-deadline-x11-proof.md)). | PASS bounded operations on current pair. FAIL full integrated interaction acceptance until current exact Discard, New, OS-close and multi-tab/fullscreen journeys are jointly requalified. The operation implementation itself is not missing. |
| D3 — complete persisted checkpoint, independent tabs, framing/scroll, elapsed excluding stopped, deliberate Play restore with no startup window | CLI state-machine, `presenter_tabs_viewports_are_saved_only_independent_and_frozen_with_exact_resume`, `presenter_heartbeat_commits_elapsed_without_semantic_change_and_survives_abrupt_exit`. Guarded five-second heartbeat, owned held raster, saved overlays, explicit reset keeping tabs. Historical actual tab/viewport/heartbeat/host restart evidence in [migration checklist](rust-migration-checklist.md); current exact host-restart and direct spotlight Stop/fresh reopen/Play/Resume PASS. | PASS bounded held/Next/checkpoint restoration, including no automatic output on open. FAIL full combined current exact tabs/framing/scroll/timer and unexpected-close matrix not independently rerun here. Private authoring recovery is a different checkpoint; do not conflate it with presentation. |
| D4 — relevant successful saved public edits refresh only displayed content; paused edits stage Next, private or unrelated edits never publish | CLI saved-only and lifecycle tests above, `presenter_layers_are_saved_only_frozen_and_private_with_archive_copy_and_restore`, `lifecycle_blocks_reexposure_of_historical_presenter_markers_and_deleted_records`. Current exact public-cards/player-links/map-fog/presenter-layers PASS. | PASS bounded public refresh, safe re-exposure and private negative canaries. Active paused Live can retain previously explicitly public pixels; a new exposure after revocation/archive/deletion is revalidated. This intentional hold is not continuing authorization for new output. |
| D5 — independent spotlight and NPC presence, Clear preserves base/presence/hint | Core `spotlight_dismissal_preserves_base_presence_and_hint` exact equality/idempotence. Unknown presence fixed neutral payload, no name/portrait access; speaking independent from persistent knowledge, neutral silhouette, speaker text/marker, Bottom/Left/Right and hide. Native `player_layers_view.rs`. Current exact presenter-layers PASS including held, Resume, expiry, stopped and delayed Stop; direct exact note spotlight Clear below. | PASS bounded composition and explicit Clear. Physical readability/coverage not measured. |
| D5 — GM-only embedded note images except explicit reviewed temporary image spotlight | [Decision and prior v30 proof](native-note-spotlight-v30-proof.md); only accepted saved managed raster, GM review/confirm, public image dimensions/pixels, no source owner/caption/alt/IDs. Current exact direct journey below verifies paused Next, exact held, Clear, Stop and independent reopen; checkpoint owns the reviewed image until Clear/New. This temporary publication never creates a Scene or changes authoring. | PASS approved temporary spotlight and private-default boundary. No implicit reuse of draft, recovery or historical private images; later source edits do not auto-revoke an independently confirmed image already owned by checkpoint. |
| D6 — player-safe noninteractive approximately four-second available-views hint, automatic switch/Resume only, show/dismiss and paused wait | [Historical hint fade proof](native-hint-fade-proof.md): actual sampled fading RGB and exact held partial-opacity image, final 480 ms visual fade. Current exact hint-fade and presenter-layers PASS. | PASS bounded behavior. GM preview mirrors available scalar; cross-process bit-identical partially faded alpha is not claimed; physical distance/readability NOT-TESTABLE. |
| D7 — independent player window, one GM preview, Live/Next toggle, separate local mode/tab history/sidebar | Native two-window scope and guarded private toggle; historical separate shell mode and navigation proof, [sidebar proof](native-sidebar-proof.md); current exact shell-modes PASS. | PASS bounded independent modes/preview; FAIL full shared sidebar/current visual parity (original broad sidebar failure is separately tracked). |
| D7 — Play enters Presenter; Stop returns previous GM workspace, clickable presenting status/halo and elapsed timer | `State::present` guards stopped Play with the one-draft transition; acknowledged player/output adoption enters Presenter, verified Stop/OS-close returns to GM, while clean manual `toggle_shell_mode` / `set_shell_mode` remain independent of publication. | PASS bounded acknowledged automatic entry/return: [exact guarded Play/Stop and player OS-close proof](native-presenter-auto-mode-proof.md) verifies Cancel/Discard/Save, sticky Stop overriding a pending Play, held pixels, active re-raise without forced mode, and exact fresh GM workspace. Complete halo/timer visual and physical acceptance remain partial. |
| D7 — selected fullscreen monitor, blank-first verification, placement loss fail closed, no automatic fallback | Historical actual virtual X11 proof at `603bbcc`, [projector output](rune-native-feasibility.md#verified-native-projector-output-linuxx11): selected geometry, blank before delayed Play, sticky Stop on placement loss, Escape. Native `present` verifies target then guarded Play; `player_projector_gate_is_blank_until_both_placement_and_pixels_and_revoke_clears`. | PASS historical single-screen virtual X11 fixture only. FAIL current exact fullscreen acceptance not separately rerun here. Physical monitor inventory, mixed DPI/hotplug, mirroring, compositor behavior NOT-TESTABLE. |
| Privacy — private rich-note links/backlinks, session-beat/image identity, private artwork/focal metadata, comparison and recovery | CLI `private_rich_note_mentions_compute_exact_backlinks_without_public_projection`, `private_note_mentions_distinguish_document_and_beat_context_and_history`, `private_dossier_artwork_metadata_is_portable_and_never_changes_player_crop`; historical [v29 mention proof](native-private-mentions-v29-proof.md), [v28 artwork proof](native-private-artwork-v28-proof.md), [beat image proof](native-beat-images-proof.md). Current exact private-mentions direct PASS; current exact comparison-image and dossier-art broad PASS. | PASS exact private reference/backlink/independent reopen slice and separately verified comparison/dossier output. FAIL all image authoring/recovery coverage cannot be inferred: original broad note-images, beat-images and private recovery receipts failed; separate targeted runs and later detached recovery proof have their own ledger. No player wire DTO includes backlink list or raw private authoring document. |
| Crafting progress / puzzle / future other-media or companion | Crafting is included as a proposed view in the working design but no complete separate crafting lifecycle/renderer is verified; puzzle integration deferred pending owner architecture approval. | FAIL crafting view requirement if treated as accepted scope; DEFERRED puzzle architecture and unapproved integrations. No native runtime certification inferred. |

## Current exact synthetic execution

Pinned development candidate from `43e5d6f`:
- host SHA-256 `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`
- native SHA-256 `ff99e527cb4e0bb97eb914626d34148960b67b82cea1b96cab048740099b066a`

Original broad run under `/tmp/native-migration-official-broad`, summary
SHA-256 `ed9f817b95279ec0ac153ad9ed5a8d9d0b07a715f8572f46a36f0f0638fc4dff`:
44/73 overall PASS; all three shards record the same executable hashes.
In-scope passing observations include shell-modes, public-cards, player-links,
map-fog, hint-fade, presenter-layers, scene-editor, worker, host-restart,
comparison-image, dossier-art and accessibility. Original sidebar,
local-elapsed-edit, artwork-knowledge, map-display, decorative-outlines,
note-images, both beat-images and private recovery failures remain preserved.
These are not collapsed into either a blanket failure of player state or a
blanket pass; reviewed targeted superseding runs are tracked in the main audit.
The original private authoring recovery receipt mismatch is not a failure of
the presentation checkpoint restoration journey.

Two additional independent, unproxied direct native journeys against this
**same immutable pair** completed exit 0 on 2026-12-07. Each launched the
ordinary native executable and its real sibling `campaign serve` in isolated
synthetic state, using actual private Xvfb/X11 windows, input and screenshots.
Neither executable changed during either journey.

| Direct journey | Result and evidence |
|---|---|
| `verify-note-spotlight-x11.py` | PASS saved note image review/confirm, paused Next versus held Live, Resume, Clear, Stop and frozen restart. Report `/tmp/native-final-audit-note-spotlight/report.json` SHA-256 `7ca7f03666c6e3500b344a7ad1f5584cb2e3c66acb3a8f86d27b8e154b1c6e6c`. Exact held blank before/after Confirm screenshot hash `49f1900b3a39dcc45c09e635787520235cf820aa1bfa5444ec7af6386cf4d819`; held image before/after Clear `5293586a015103fb6559a10d92df8892e22009251f910fcd365f0af719d3c654`. Independent CLI readback finds same entire authoring, stopped Live null, held image checkpoint and cleared Next. Fresh GUI opens without player window; explicit Play restores held image, Resume clears it, final Stop and independent readback unchanged. |
| `verify-private-mentions-x11.py` | PASS exact private mention authored, inline navigation, computed backlink, fresh reopen and player privacy. Report `/tmp/native-final-audit-private-mentions/report.json` SHA-256 `9705035f28c0fa686aa356f5271767ddae0aea11bc137eca7d0fdd028fe27968`. Actual computed-backlink screenshot SHA-256 `36b34e2cf96e972d7a7e7de18b85b6a0723fcd7118dfb5eb39f8d218ee436494`; fresh inline mention screenshot `ff8619ef9ca91a341e6705fd0cf0acde9def3f571e5e38817a8c1a3ebf5d00c6`. Ordinary sibling host verified on open and reopen; independent fresh readback retained in artifact folder. |

Reproduction uses repository scripts with executable path then a fresh output
directory argument, e.g.
`/usr/bin/python3 apps/campaign-native/scripts/verify-note-spotlight-x11.py /tmp/native-migration-final-pair/campaign-native /tmp/new-spotlight-proof`;
the mention script takes the same arguments. The private X11 runner environment
uses `CAMPAIGN_XVFB`, `CAMPAIGN_XDOTOOL`, local extracted X11
`LD_LIBRARY_PATH` and Mesa software Vulkan ICD. Reports retain script and
helper checksums and before/after executable checksums. Temporary paths are
local evidence, not portable release artifacts. Historical screenshots and
proofs in the repository remain reviewable. No project source, other verifier,
or original user campaign was changed during this focused audit.

## External and distinct release gates

- NOT-TESTABLE: physical Linux presentation host, real secondary display/projector,
  DPI/negative-coordinate/overlap/hotplug/mirror combinations on actual output,
  room-distance readability, responsiveness and OS control behavior. Historical
  synthetic monitor inventories and single X11 virtual fullscreen geometry are
  useful but not substitute hardware. The app cannot guarantee OS/compositor
  pixels outside its own verified window. Wayland fullscreen projector output
  is deliberately unavailable rather than silently falling back; Windows/macOS
  are later platforms per owner decision.
- FAIL/unqualified: current optimized distribution pair, complete current
  regression and actual current fullscreen/tabs/elapsed interaction matrix.
  Historical optimized Linux candidate proof is a different binary pair.
- NOT-TESTABLE: representative copied owner packages and actual deployment
  machine, until supplied; never migrate the only original campaign in a test.
- Any remaining private/public contract discrepancy must be resolved by
  allowlisted saved projections, never raw campaign content or broadened
  disclosure. Explicit source review and current exact negative canaries are
  prerequisites for future approved public views.
