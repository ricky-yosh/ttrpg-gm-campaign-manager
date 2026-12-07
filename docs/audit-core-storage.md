# Independent core, portable storage and recovery audit

**Scope:** feature source through `b682c72`, current Rust migration branch.
The checked-in [migration checklist](rust-migration-checklist.md) is the
product ledger; [cutover readiness](native-cutover-readiness.md) documents
remaining platform/owner gates. This audit is a traceability review of the
standalone core, typed CLI, package continuity, and recovery, **not** a
full native GUI or redistribution qualification. No original campaign was
opened, changed, or copied for this audit, and no legacy source was changed.

## Evidence and status conventions

- **Verified synthetic:** implementation and named tests/proof directly
  cover this behavior; no assertion about a unique original campaign or
  physical platform.
- **Partial:** implementation/proof is narrower than the requirement, or a
  verification gate remains open.
- **Open:** material outstanding scope or current negative evidence.
- Existing current root verification is recorded as 310 all-feature tests
  (215 core, 69 public CLI journeys, 21 media, 3 CLI and 2 diagnostics),
  strict Clippy and fmt in [cutover readiness](native-cutover-readiness.md)
  and [unapplied recovery proof](native-unapplied-recovery-proof.md).
  These are prior recorded results, not a fresh full build by this reviewer.
- This audit used the exact immutable combined development host
  `/tmp/native-migration-final-pair/campaign`, SHA-256
  `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`,
  matching the current combined native proof. Focused synthetic actual CLI
  result below; no broad regression or crate rebuild was necessary.
- The selected current broad regression is running independently and is
  not certified by this audit. The historical optimized local Linux
  candidate and dependency review are separate from this development pair.

## Requirements-to-source-and-test matrix

| Requirement / owner decision | Current implementation references | Exact verification references | Assessment / remaining gate |
| --- | --- | --- | --- |
| A1, standalone Rust core and typed general host; GPU/UI not in headless workspace | [Root manifest](../Cargo.toml), [core manifest](../crates/campaign-core/Cargo.toml) pinned Turso 0.8.0, [CLI manifest](../crates/campaign-cli/Cargo.toml), [media crate](../crates/campaign-media/Cargo.toml); legacy adapter default-off `legacy-sqlite`; native nested workspace consumes general host over stdio. | Prior current root all-feature verification above includes legacy adapter checks; actual no-proxy sibling native executable and general host in [direct-link](native-specialized-draft-navigation-proof.md) and [A/B/C](native-unapplied-recovery-proof.md) evidence. | **Verified synthetic** architecture and shared core. Retain reference app; final current legacy-shell/representative original-package continuity and release review are not implied by root adapter tests. |
| A2, create/open/inspect/save/close/switch; explicit dirty handling and exact ownership/revision | [session.rs](../crates/campaign-core/src/campaign/session.rs) `campaign_new/open/close/save`, guarded revisions and `Storage::open` lock; native separate Apply/Save and navigation disposition. | `author_validate_undo_save_and_reopen_through_real_host`, `failed_switch_and_busy_packages_preserve_working_session`, `rejected_actions_preserve_state_history_and_persisted_package`, `guarded_campaign_close_releases_writer_without_saving_and_keeps_host_alive` in [CLI journeys](../crates/campaign-cli/tests/journeys.rs). Fresh focused second-host busy/close/open proof below; [native Close/recovery](native-recovery-proof.md), [direct guarded disposition](native-specialized-draft-navigation-proof.md). | **Verified synthetic.** Single writer per package for cooperating native/legacy core. External tools ignoring locks, actual original-package copies and complete physical desktop acceptance remain outside proof. |
| A3, portable `.campaign` package, immutable hashed managed assets and previous version compatibility | [storage.rs](../crates/campaign-core/src/campaign/storage.rs) `open`, `save_impl` and raw reference enumerator; [schema](../crates/campaign-core/src/campaign/schema.sql) current user_version **30**; [migrations](../crates/campaign-core/src/campaign/migrations.rs), [legacy repository](../crates/campaign-core/src/campaign/repository.rs), [assets](../crates/campaign-core/src/campaign/assets.rs). | Core `turso_reads_and_upgrades_every_historical_version`, `verified_copy_preserves_every_database_version_without_migration` (1–30); `complex_legacy_package_round_trips_through_turso_after_moving`, `legacy_creature_snapshot_omission_and_stale_echo_preserve_native_catalog_and_checkpoint`, `v28_private_artwork_rejects_mislabeled_packages_and_survives_legacy_writer`; CLI `full_cross_record_authoring_journey_reopens_in_fresh_process`, `asset_import_and_corrupt_or_missing_assets_keep_active_campaign`; v26→27 actual older-reader rejection in migration checklist. [v28 private art](native-private-artwork-v28-proof.md), [v29 mentions](native-private-mentions-v29-proof.md), [v30 spotlight](native-note-spotlight-v30-proof.md). | **Verified synthetic**, current exact v30 host. Version 1–30 read/copy matrix covers fixture versions; migration only on explicit write; future versions fail closed. No claim that every unknown external SQL table is a managed asset source or that owner originals have been tested. |
| A4, first Save atomic no-clobber publication and verified adoption | [backup.rs](../crates/campaign-core/src/campaign/backup.rs) same-filesystem private staging and no-replace publish; [session.rs](../crates/campaign-core/src/campaign/session.rs) `campaign_save` stage/readback/adoption, structured `published_not_adopted`; ordinary DB transaction rollback. | `first_save_rejected_stage_verification_and_destination_race_leave_draft_unchanged`, `first_save_postpublication_lock_failure_reports_path_and_preserves_both_packages`, `first_save_rejects_adoption_if_a_competing_writer_edited_published_records`, storage `first_save_workspace_insert_failure_does_not_commit_campaign_records`, `failed_write_rolls_back_and_next_save_can_succeed`; [current A/B/C native first-Save](native-unapplied-recovery-proof.md). | **Verified synthetic** ordinary failure/race isolation. **Open:** abrupt termination before rename can leave private hidden staging; no comprehensive abandoned staging discovery/GC or physical power-loss/fsync guarantee. The published-not-adopted package is not silently deleted or replaced. |
| A4, verified committed Save Copy, portability, committed checkpoints | `Storage::copy_committed` uses Turso `VACUUM INTO`, raw schema JSON asset-reference extraction, only verified managed references, verified typed reopen and atomic no-clobber destination. | `verified_save_copy_preserves_committed_campaign_and_checkpoint_without_touching_source`, `backup_reference_inventory_covers_schema_json_columns`, `verified_copy_preserves_assets_in_raw_tolerated_legacy_workspace_fields`, `verified_copy_preserves_every_database_version_without_migration`; [native recovery/Close proof](native-recovery-proof.md). Focused actual A-only v30 copy below, original lock retained. | **Verified synthetic** committed snapshot, including saved workspace/player checkpoint, not dirty draft or uncommitted timers. No silent overwrite, no ZIP format or automatic full-backup policy; unreferenced asset GC intentionally not established. Linux exercised, other OS rename implementations not independently qualified. |
| A4 recovery decision: automatic bounded crash recovery distinct from Save; A saved, B accepted, C unapplied | [recovery.rs](../crates/campaign-core/src/campaign/recovery.rs) `checkpoint`, `checkpoint_with_prefix`, `read_verified`, `AutoStore::checkpoint/list`; [session.rs](../crates/campaign-core/src/campaign/session.rs) `recovery_checkpoint/auto_checkpoint/restore`, digest-bound `recovery.readDraft`. v1 omits C and independent Presenter preference exactly; v2 requires nonempty C, bounded 512 fields/4 MiB, full snapshot 112 MiB. Private store retains five snapshots; no path dereference of C as authoring. Native retained C review and fresh-fork exact recheckpoint, no implicit Apply or Save. | `explicit_unsaved_recovery_is_immutable_and_restores_a_fresh_detached_draft`, `recovery_from_saved_source_preserves_package_and_presenter_and_embeds_managed_images`, `recovery_restore_guard_binds_exact_verified_snapshot_previously_inspected`, `automatic_recovery_retains_accepted_draft_after_abrupt_host_exit_without_saving_source`; core `private_automatic_store_bounds_retention_and_isolates_corruption`, `legacy_recovery_rejects_explicit_empty_or_null_draft_fields`, `managed_images_are_inlined_and_source_is_never_needed_for_restore`, `malformed_integrity_and_external_references_fail_closed`, `symlink_destination_and_source_escape_are_rejected`. [A/B/C no-proxy](native-unapplied-recovery-proof.md) exact current pair, original before/after equal, detached B-only saved after C explicit discard, C recheckpoint verified. Focused actual CLI below. | **Verified synthetic, bounded** explicit/manual and automatic restore/discovery, no original overwrite. **Partial:** C is review/copy only, not editor rehydration; unsupported specialized input/IME/geometry and aggregate limits remain. Automatic checkpoint may omit over-budget local fields with explicit warning; near 112 MiB aggregate boundary still limits B+C. No guarantee of power-loss durability, automatic merge, unlimited retention, or recovery of every instantaneous edit. |
| A5, typed discoverable JSON-RPC, structured errors, revisions, ordered local events, no automatic replay | [session.rs](../crates/campaign-core/src/campaign/session.rs) discovery method DTO registry and dispatcher, [CLI](../crates/campaign-cli/src/main.rs) NDJSON, [state journal](../crates/campaign-core/src/campaign/state_events.rs); [image operations](../crates/campaign-core/src/campaign/image_operations.rs) one bounded pure worker slot. | `protocol_errors_and_notifications_do_not_corrupt_stream`, `cli_run_drives_child_host_and_returns_operation_exit_status`, `cli_run_forwards_large_open_inspect_and_save_responses`, `local_state_events_are_ordered_bounded_gap_aware_and_payload_free`; [native restart/cursor](native-host-restart-proof.md), [native map/Scene jobs](native-image-jobs-proof.md). Actual current host discovery **141** matching method/input and output schema keys, 64 queries and 77 mutations. | **Partial, current negative contract test:** checked-in [Draft 2020-12 actual CLI consumer](../crates/campaign-cli/tests/verify_output_schemas.py) is still hardcoded to 137 expected methods and fails immediately against the exact v30 host. Missing consumer cases: `presentation.noteImage.preview`, `recovery.autoCheckpoint`, `recovery.autoList`, `recovery.readDraft`. Generated registry presence alone is not full actual-reply validation. Extend consumer and strict v2 summary/readback negatives before declaring complete. Persisted writes not cancellable/replayable once sent; native pure map/Scene job cancellation discards result, not codec interruption; no network attachment. |
| A6, full general CLI; isolated default-off dev diagnostics | [CLI manifest](../crates/campaign-cli/Cargo.toml) default-run general `campaign`; `campaign-debug` requires development-diagnostics, not distributed. | Current root recorded 69 actual public CLI journeys and 2 opt-in diagnostics tests. [Linux distribution](linux-native-distribution.md), historical [optimized no-proxy sibling candidate](native-current-optimized-linux-candidate-proof.md), [notice review](linux-current-candidate-notice-review.md). | **Partial:** exact current v30 development pair validated locally; prior optimized candidate predates owner-approved added work. Require current locked release candidate, actual private/physical qualification, dependency/source/notice and install review. No shipping debug fixture or network/companion expansion. |
| A7, bounded semantic Undo/Redo, session-only (owner-approved), independent workspace/Presenter histories | [history.rs](../crates/campaign-core/src/campaign/history.rs) bounded 100 entries/16 MiB, session in-memory; [native_workspace.rs](../crates/campaign-core/src/campaign/native_workspace.rs) and [presenter_tabs.rs](../crates/campaign-core/src/campaign/presenter_tabs.rs) independent checkpoints. | `campaign_history_covers_creation_updates_deletion_and_noop_without_restart`, `item_fields_and_inventory_history_restore_compound_values`, `typed_gm_workspace_is_independently_checkpointed_and_restored`, `presenter_heartbeat_commits_elapsed_without_semantic_change_and_survives_abrupt_exit`, `gm_session_atlas_player_links_workspace_and_recovery_integrate_in_one_campaign`. Current detached A/B/C exact history empty. | **Verified synthetic** session-only owner decision. Persistent campaign Undo/Redo intentionally not implemented. Camera, private tab/layout and public checkpoint navigation are distinct; UI grouping still follows actual feature-specific proofs. |
| B8/A3 continuity, archive-first and explicit destructive confirmation; exact historical links | [record_lifecycle.rs](../crates/campaign-core/src/campaign/record_lifecycle.rs), [record_connections.rs](../crates/campaign-core/src/campaign/record_connections.rs), [repository.rs](../crates/campaign-core/src/campaign/repository.rs) legacy reconciliations. | `archive_first_lifecycle_preserves_history_and_requires_confirmed_permanent_deletion`, `generic_relationships_require_exact_active_new_targets_and_preserve_legacy_history`, `legacy_session_links_preserve_exact_ids_labels_and_historical_targets`, `thread_origin_preserves_exact_session_beat_history_and_dossier_atomicity`; legacy stale snapshot/native-authored sidecar preservation fixtures. | **Verified synthetic** exact identities, retained missing/archived history, no inferred publication. Owner representative packages remain required; legacy reference writes are compatibility adapter only. |
| D1–D4/storage, independent saved-only player checkpoint and stale re-exposure protection | [presenter.rs](../crates/campaign-core/src/campaign/presenter.rs), `Storage::save_checkpoint/load_checkpoint`, bounded public frame, independent revision and elapsed heartbeat, validated held Pause, exact saved sources, explicit permission and revocation. | `presentation_live_next_checkpoint_restore_is_saved_only_and_player_safe`, `failed_presentation_checkpoint_write_preserves_live_and_authoring`, `lifecycle_blocks_reexposure_of_historical_presenter_markers_and_deleted_records`, `presenter_layers_are_saved_only_frozen_and_private_with_archive_copy_and_restore`, `confirmed_temporary_note_image_spotlight_preserves_frozen_live_and_checkpoints`; [v30 temporary spotlight](native-note-spotlight-v30-proof.md) and [exact rich fragment held pixels](native-rich-fragment-proof.md). | **Verified synthetic** stored state/paused semantics and public privacy, restore stopped/null rather than auto-publish. Recovery excludes Presenter entirely; committed Save Copy preserves checkpoint. Physical Linux projector/mixed DPI/hotplug/Wayland remain external gates. |

## Independently repeated focused actual CLI check

A temporary synthetic folder outside the repo contained a fresh private
`HOME` and `XDG_STATE_HOME`; two real `campaign serve` children exercised:

1. Discovery key equality: 141 methods/input and 141 output schema keys,
   64 queries and 77 mutations.
2. New campaign with one NPC A, explicit first Save, second child opening
   the source rejected with structured storage error; second child's
   campaign remained null.
3. First child accepted a second NPC B without Save. Explicit automatic
   checkpoint supplied one exact review field C containing Unicode and LF.
   Returned count 1 and independently computed compact-array SHA-256
   `900b12f2ad16f422393dedea6e6da1bd1b35fe736869f01329e5efb6edb094b0`
   matched. Working campaign unchanged by checkpoint.
4. Save Copy returned databaseVersion 30; second child opened copy with
   exactly saved A, not B. Explicit Close released copy. Incorrect
   `recovery.readDraft` digest rejected `recovery_changed`; correct digest
   returned exact C.
5. Digest-bound restore produced fresh unsaved identity, path null and
   dirty; accepted B matched exactly, C absent from campaign payload,
   history empty and Live null. First detached Save retained B alone.
6. Both children exited normally; third fresh child opened original with
   exactly saved A and Live null. Temporary folder cleaned by its own
   context manager.

The first audit attempt used an obsolete discovery key `inputSchemas`
instead of the actual `methods` field and failed before any data creation;
the corrected actual check above passed. The separate checked-in standards
consumer was also run and failed exactly at its hardcoded 137-method set
assertion (exit 1), independently confirming the A5 gate. Neither check
used owner data.

## Priorities / documentation drift

1. Close A5 current consumer gap with explicit fixture replies and local-only
   Draft 2020-12 validation of all 141 advertised methods (plus meaningful
   negative summary/preview/digest cases). Do not weaken the exact set guard.
2. Update stale top-level A3/A5 checklist summaries (v1–27/137) and
   [headless recovery contract](headless-development.md) accepted-only
   recovery wording to v1–30/141 and bounded C v2: distinguish manual
   v1/no-C, automatic v1/v2, private `recovery.readDraft`, digest/count, and
   copy-only review. Later exact ledger entries already distinguish them;
   this independent audit does not rewrite other docs.
3. No original-package trial yet. After owner supplies verified copies,
   fixed host fresh open/no-write, committed Save Copy, moved-copy asset
   resolution and fresh reopen should compare exact owner/linked records,
   workspace, checkpoint and version. Keep the only original untouched.
4. Maintain explicit known limits: crash-abandoned first-Save stages and
   physical power-loss durability, aggregate snapshot and specialized C
   coverage limits, managed-asset GC considering history/checkpoints. These
   are not evidence of observed original data loss; don't silently perform
   destructive cleanup or claim they were solved by auto recovery.
5. External release/physical/device and legal redistribution gates, puzzle
   runtime decision, and final current optimized default-off artifact remain
   owned by the broader migration plan. Linux first; no Windows/macOS
   qualification or reference retirement claimed.


## Superseding current v30 standards consumer verification

The test-only consumer was extended without changing the protocol, product
source or the exact method-set assertion. Against the same immutable v30
host, the corrected verifier passes **351 actual successful results across
all 141 advertised Draft 2020-12 schemas** (local-only, no external schema
retrieval), checking every advertised input schema document as well.
The four missing method fixtures now exercise:

- empty private automatic list, accepted-only v1 checkpoint with both
  private-field metadata fields omitted, v2 checkpoint with exact Unicode
  and LF string-pair SHA-256, list/inspect/readback of both, and clean
  saved A with only local C and exact saved-source provenance;
- strict four-field saved note-image preview with independent source plus
  image digest, no private note text, caption, ID or source in the result;
  actual temporary spotlight held Pause, Resume, and Clear responses,
  unchanged campaign/history and exact player-image allowlist;
- standards rejection of added private/unknown fields, missing required
  fields, invalid numeric/string/null types, malformed tuple arity and
  nested public source/caption injection. Canonical count/digest coupling,
  exact omitted v1 metadata, exact digest bytes and no authoring mutation
  are checked as actual semantic assertions in addition to structural
  schema validation. Some generated primitive schema constraints remain
  wider than runtime semantic validation (e.g. digest string format and
  optional null); no stronger standards constraint is claimed.

Host hash unchanged; verifier SHA-256
`1fef7cfd93dcd040426605b3ae45f928c854802bc645d2cc57a3d934fe84487c`.
Final output `/tmp/audit-v30-schema-verifier-final.log`, exit 0.
The preceding failure is preserved above as the observed audit baseline;
it is superseded by this test-only consumer correction, not a product
runtime fix. This closes the identified 137-versus-141 coverage gap, not
the broader platform/release/owner-data gates.
