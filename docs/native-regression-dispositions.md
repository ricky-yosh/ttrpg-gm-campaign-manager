# Native GUI regression dispositions

The immutable development pair is recorded in [independent audit](native-requirements-audit.md). Original official 73-case suite evidence: `/tmp/native-migration-official-broad/summary.json` (SHA-256 `ed9f817b95279ec0ac153ad9ed5a8d9d0b07a715f8572f46a36f0f0638fc4dff`). Original full suite **44 PASS / 29 FAIL**, all three shards complete. Prior 53/63 and later selected results remain in their [historical record](native-broad-debug-regression-689dc52.md); intervening successful narrow proofs are not a retroactive suite pass.

| Case | Original official | Diagnosis / disposition | Subsequent case evidence |
|---|---|---|---|
| command-palette | PASS | Current pinned-pair actual verifier passed. | — |
| campaign-settings-known | PASS | Current pinned-pair actual verifier passed. | — |
| visible-records | PASS | Current pinned-pair actual verifier passed. | — |
| visible-dossiers | PASS | Current pinned-pair actual verifier passed. | — |
| tab-view-positions | PASS | Current pinned-pair actual verifier passed. | — |
| comparison-record-positions | PASS | Current pinned-pair actual verifier passed. | — |
| record-editor-view-positions | PASS | Current pinned-pair actual verifier passed. | — |
| docking | PASS | Current pinned-pair actual verifier passed. | — |
| item-catalog | PASS | Current pinned-pair actual verifier passed. | — |
| item-page | FAIL | Historical dirty-navigation expectation; explicit Cancel required before owner Apply. | PASS — `/tmp/native-audit-rerun-0/item-page` |
| note-images | FAIL | Prepared image draft held by navigation prompt; exact local insertion not applied in original run. | Pending exact rerun |
| local-elapsed-edit | FAIL | Intentional exact local NPC Cancel during elapsed-only worker superseded old disabled-Cancel expectation; must prove no host action. | FAIL — `/tmp/native-audit-rerun-2/local-elapsed-edit` |
| beat-images-recovery | FAIL | Private autoCheckpoint omitted from pre-recovery mutation allowlist. | Pending exact rerun |
| faction-membership | PASS | Current pinned-pair actual verifier passed. | — |
| hierarchy-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| location-atlas-preparation | PASS | Current pinned-pair actual verifier passed. | — |
| npc-literal-metadata | PASS | Current pinned-pair actual verifier passed. | — |
| note-plain-copy | PASS | Current pinned-pair actual verifier passed. | — |
| compound-pin | PASS | Current pinned-pair actual verifier passed. | — |
| compound-pin-recovery | PASS | Current pinned-pair actual verifier passed. | — |
| map-authoring | PASS | Current pinned-pair actual verifier passed. | — |
| map-fog | PASS | Current pinned-pair actual verifier passed. | — |
| hint-fade | PASS | Current pinned-pair actual verifier passed. | — |
| scene-editor | PASS | Current pinned-pair actual verifier passed. | — |
| shell-modes | PASS | Current pinned-pair actual verifier passed. | — |
| sidebar | FAIL | Stale schema 27 assertion after actual v30 journey. | PASS — `/tmp/native-audit-rerun-1/sidebar` |
| nonfocused-directory-positions | FAIL | Strict RGB comparison between different passive-worker paint phases; first revised verifier also had missing GetText method argument. | FAIL — `/tmp/native-audit-rerun-2/nonfocused-directory-positions` |
| records | PASS | Current pinned-pair actual verifier passed. | — |
| search | FAIL | New dirty-navigation prompt blocked legacy next action. | PASS — `/tmp/native-migration-corrected-1/search` |
| search-pagination | FAIL | New dirty-navigation prompt blocked dossier Cancel. | PASS — `/tmp/native-audit-rerun-0/search-pagination` |
| story-directory | FAIL | Keyboard activation lost during passive checkpoint; no workspace mutation observed before failure. | PASS — `/tmp/native-audit-rerun-1/story-directory` |
| inventory-page | FAIL | Dirty-navigation disposition needed before Apply. | PASS — `/tmp/native-audit-rerun-2/inventory-page` |
| thread-page | FAIL | Dirty-navigation disposition needed before Apply. | Pending exact rerun |
| capture-origin | FAIL | New draft prompt prevented later capture/Save actions. | Pending exact rerun |
| session-places | FAIL | New prompt prevented subsequent form confirmation. | Pending exact rerun |
| connected-sessions | PASS | Current pinned-pair actual verifier passed. | — |
| session-beats-recovery | FAIL | Scheduled path did not reach expected confirmed recovery. | Pending exact rerun |
| beat-images | FAIL | Private autoCheckpoint omitted from historical allowlist; subsequent retrospective actual fresh reopen passed. | Retrospective PASS — preserved original edit, exact postconditions and fresh reopen (`/tmp/native-beat-retrospective.log`); complete new rerun pending. |
| artwork-knowledge | FAIL | Scheduled Browse action not admitted; file dialog absent. | Pending exact rerun |
| note-range-replace | PASS | Current pinned-pair actual verifier passed. | — |
| creature-markers | PASS | Current pinned-pair actual verifier passed. | — |
| creature-recovery | PASS | Current pinned-pair actual verifier passed. | — |
| decorative-outlines | FAIL | Actual UI wait timeout; unresolved pending rerun. | Pending exact rerun |
| pin-session-history | PASS | Current pinned-pair actual verifier passed. | — |
| image-jobs | PASS | Current pinned-pair actual verifier passed. | — |
| public-cards | PASS | Current pinned-pair actual verifier passed. | — |
| presenter-layers | PASS | Current pinned-pair actual verifier passed. | — |
| host-restart | PASS | Current pinned-pair actual verifier passed. | — |
| campaign-settings-unknown | PASS | Current pinned-pair actual verifier passed. | — |
| visible-summary-kinds | PASS | Current pinned-pair actual verifier passed. | — |
| comparison-image | PASS | Current pinned-pair actual verifier passed. | — |
| accessibility | PASS | Current pinned-pair actual verifier passed. | — |
| dossiers-inventory | FAIL | Historical status expected blocked navigation rather than cancellation. | PASS — `/tmp/native-migration-corrected-1/dossiers-inventory` |
| item-page-new | PASS | Current pinned-pair actual verifier passed. | — |
| story-editors | FAIL | Historical status; first correction passed main owner updates but later extra-thread creation not dispatched. | Pending exact rerun |
| rich-structure | FAIL | Historical blocked-navigation status instead of explicit prompt/Cancel. | PASS — `/tmp/native-migration-corrected-1/rich-structure` |
| npc-reference | FAIL | Private recovery method omitted from legacy mutation allowlist. | PASS — `/tmp/native-migration-corrected-1/npc-reference` |
| npc-identity-links | FAIL | Validation/activation timing while passive checkpoint. | PASS — `/tmp/native-migration-corrected-1/npc-identity-links` |
| deferred-gm-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| session-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| session-beats | FAIL | New disposition prompt blocked remaining editor actions. | Pending exact rerun |
| relationships | FAIL | Relationship control clipped by outdated fixed viewport. | Pending exact rerun |
| dossier-art | PASS | Current pinned-pair actual verifier passed. | — |
| npc-dossier-page | PASS | Current pinned-pair actual verifier passed. | — |
| location-atlas-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| location-faction-dossier-page | FAIL | Redo gesture not dispatched during passive-worker timing. | Pending exact rerun |
| npc-dossier-art-page | FAIL | Prepared portrait action not admitted; exact result not verified. | Pending exact rerun |
| note-clipboard-art-bearing | FAIL | Both images not simultaneously visible in old viewport during expanded confirmation UI. | Pending exact rerun |
| note-range-delete | PASS | Current pinned-pair actual verifier passed. | — |
| map-display | FAIL | Ruler expected exact value did not appear; actual current workflow pending. | Pending exact rerun |
| player-links | PASS | Current pinned-pair actual verifier passed. | — |
| worker | PASS | Current pinned-pair actual verifier passed. | — |
| recovery | FAIL | Second deliberate immutable checkpoint rejection missing from trace. | Pending exact rerun |

The historical failure rows must remain visible even when superseded. No mutation count, exact record equality, held pixel assertion or privacy check is discarded merely to achieve a passing test. A fresh whole suite on any changed application binary is another gate.
