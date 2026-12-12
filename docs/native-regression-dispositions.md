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
| note-images | FAIL | Prepared image draft held by navigation prompt; exact local insertion not applied in original run. | FAIL — `/tmp/native-audit-rerun-1/note-images`; strict larger-viewport rerun PASS — `/tmp/native-audit-note-images-reviewed` (NPC, Session, Thread exact history/raw/private raster). |
| local-elapsed-edit | FAIL | Intentional exact local NPC Cancel during elapsed-only worker superseded old disabled-Cancel expectation; must prove no host action. | FAIL — `/tmp/native-audit-rerun-2/local-elapsed-edit`; strict targeted read-only AT-SPI timed rerun PASS — `/tmp/native-audit-local-elapsed-fast6` (68 exact successful pairs, six owners, held pixels, unchanged fresh raw). |
| beat-images-recovery | FAIL | Private autoCheckpoint omitted from pre-recovery mutation allowlist. | PASS — `/tmp/native-audit-rerun-0/beat-images-recovery` |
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
| nonfocused-directory-positions | FAIL | Strict RGB comparison between different passive-worker paint phases; first revised verifier also had missing GetText method argument. | FAIL — `/tmp/native-audit-rerun-2/nonfocused-directory-positions`; strict same-phase rerun PASS — `/tmp/native-audit-nonfocused-sync-proof-v2` (zero pane differences and exact saved positions). |
| records | PASS | Current pinned-pair actual verifier passed. | — |
| search | FAIL | New dirty-navigation prompt blocked legacy next action. | PASS — `/tmp/native-migration-corrected-1/search` |
| search-pagination | FAIL | New dirty-navigation prompt blocked dossier Cancel. | PASS — `/tmp/native-audit-rerun-0/search-pagination` |
| story-directory | FAIL | Keyboard activation lost during passive checkpoint; no workspace mutation observed before failure. | PASS — `/tmp/native-audit-rerun-1/story-directory` |
| inventory-page | FAIL | Dirty-navigation disposition needed before Apply. | PASS — `/tmp/native-audit-rerun-2/inventory-page` |
| thread-page | FAIL | Dirty-navigation disposition needed before Apply. | PASS — `/tmp/native-audit-rerun-0/thread-page` |
| capture-origin | FAIL | New draft prompt prevented later capture/Save actions. | PASS — `/tmp/native-audit-rerun-1/capture-origin` |
| session-places | FAIL | New prompt prevented subsequent form confirmation. | PASS — `/tmp/native-audit-rerun-2/session-places` |
| connected-sessions | PASS | Current pinned-pair actual verifier passed. | — |
| session-beats-recovery | FAIL | Scheduled path did not reach expected confirmed recovery. | PASS — `/tmp/native-audit-rerun-0/session-beats-recovery` |
| beat-images | FAIL | Private autoCheckpoint omitted from historical allowlist; subsequent retrospective actual fresh reopen passed. | PASS — `/tmp/native-audit-rerun-1/beat-images` |
| artwork-knowledge | FAIL | Scheduled Browse action not admitted; file dialog absent. | FAIL — `/tmp/native-audit-rerun-2/artwork-knowledge`; separate seven-slot actual X11 PASS using text paths, not native picker (see below); separate exact real GTK Browse PASS also recorded. |
| note-range-replace | PASS | Current pinned-pair actual verifier passed. | — |
| creature-markers | PASS | Current pinned-pair actual verifier passed. | — |
| creature-recovery | PASS | Current pinned-pair actual verifier passed. | — |
| decorative-outlines | FAIL | Actual UI wait timeout; unresolved pending rerun. | PASS — `/tmp/native-audit-rerun-0/decorative-outlines` |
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
| story-editors | FAIL | Historical status; first correction passed main owner updates but later extra-thread creation not dispatched. | PASS — `/tmp/native-audit-rerun-1/story-editors` |
| rich-structure | FAIL | Historical blocked-navigation status instead of explicit prompt/Cancel. | PASS — `/tmp/native-migration-corrected-1/rich-structure` |
| npc-reference | FAIL | Private recovery method omitted from legacy mutation allowlist. | PASS — `/tmp/native-migration-corrected-1/npc-reference` |
| npc-identity-links | FAIL | Validation/activation timing while passive checkpoint. | PASS — `/tmp/native-migration-corrected-1/npc-identity-links` |
| deferred-gm-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| session-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| session-beats | FAIL | New disposition prompt blocked remaining editor actions. | PASS — `/tmp/native-audit-rerun-2/session-beats` |
| relationships | FAIL | Relationship control clipped by outdated fixed viewport. | PASS — `/tmp/native-audit-rerun-0/relationships` |
| dossier-art | PASS | Current pinned-pair actual verifier passed. | — |
| npc-dossier-page | PASS | Current pinned-pair actual verifier passed. | — |
| location-atlas-navigation | PASS | Current pinned-pair actual verifier passed. | — |
| location-faction-dossier-page | FAIL | Redo gesture not dispatched during passive-worker timing. | PASS — `/tmp/native-audit-rerun-1/location-faction-dossier-page` |
| npc-dossier-art-page | FAIL | Prepared portrait action not admitted; exact result not verified. | PASS — `/tmp/native-audit-rerun-2/npc-dossier-art-page` |
| note-clipboard-art-bearing | FAIL | Both images not simultaneously visible in old viewport during expanded confirmation UI. | PASS — `/tmp/native-audit-rerun-0/note-clipboard-art-bearing` |
| note-range-delete | PASS | Current pinned-pair actual verifier passed. | — |
| map-display | FAIL | Ruler expected exact value did not appear; actual current workflow pending. | PASS — `/tmp/native-audit-rerun-1/map-display` |
| player-links | PASS | Current pinned-pair actual verifier passed. | — |
| worker | PASS | Current pinned-pair actual verifier passed. | — |
| recovery | FAIL | Second deliberate immutable checkpoint rejection missing from trace. | PASS — `/tmp/native-audit-rerun-2/recovery` |

The historical failure rows must remain visible even when superseded. No mutation count, exact record equality, held pixel assertion or privacy check is discarded merely to achieve a passing test. A fresh whole suite on any changed application binary is another gate.

### Separate artwork acceptance

Independent readiness-driven X11 on the immutable baseline pair applied all seven distinct managed artwork slots, three knowledge classifications, exactly one owner update each for NPC, Location, Faction, Item, and one Save. Fresh independent reopen matched whole saved records; private canaries and GM-only artwork stayed out of public payloads. Evidence `/tmp/native-audit-artwork-seven-x11/wire.jsonl` (SHA-256 `2a392887a581581b7118c85176cd22b5c2bd3b334d16854fbb469a0e833fc524`), `saved.png` (`6c55658fa6daa9aaeff65ee93dbe98549f5c694f7da3fe3ee02c6c2dd0eb0fcc`). This alternate path used explicit file paths rather than the native picker; the original picker regression **remains FAIL**. Twenty-four passive recovery checkpoint rejection pairs were observed and are not counted as recovery acceptance.

The corrected official rerun of the 24 remaining original failures completed **20 PASS / 4 FAIL** (all three reports `/tmp/native-audit-rerun-{0,1,2}/report.json`). Five earlier corrected cases passed independently. Thus 69 of the original 73 have an official successful case run on the immutable baseline pair; the later strict nonfocused position proof raises separate exact acceptance coverage to 70. Never interpret this as a single all-green 73-case run.

Independent strict elapsed-only rerun (all six owners) used a bounded 25s local observation budget within the unchanged 30s transport deadline and isolated recovery state. Five exact private checkpoint receipts succeeded at revision 1. Exact local NPC Cancel was allowed during the held acknowledgement; other five owners retained text/focus and canceled only after release. Earlier stale-paint, deadline, missing isolated recovery-state attempts remain failed evidence. This raises separate baseline case acceptance coverage to 71/73.

The corrected note-image verifier used a larger 1800×2400 render surface to expose both full image pixels and controls. All original exact pixel, owner transition, Undo/Redo, one owner write/Save, asset and fresh-raster assertions passed on NPC, Session and Thread. Separate baseline exact coverage is now 72/73; the original native picker regression remains open.

Independent focused native Browse acceptance used the actual Linux GTK/XDG FileChooser in a private D-Bus/Xvfb session. Actual Browse opened “Choose artwork for this exact record slot”; Ctrl+L typed the path inside the GTK chooser, Return selected it, the native candidate path was exact, and confirmed preparation/apply then one NPC update and one Save succeeded. Fresh raw owners/public projection and stopped/null Live matched, all receipt pairs succeeded including two private checkpoints, held PNGs byte-identical. `/tmp/native-audit-artwork-picker-x11/report.json` SHA-256 `8b6984992f3c6b3379c752c7eec2952680f88ab37873eb09de183c17af18b89b`; wire SHA-256 `3fb31209f1668183d729d9d9e7500432f63798c4d2b32d6728bd21dd4a1e8c77`. Substantive test coverage of the picker is now demonstrated separately; the single original fixed-schedule seven-slot test still has its historical FAIL. A combined actual replacement has now passed, not a retroactive original pass.

The reviewed replacement official `artwork-knowledge` case (`86e127b`) passed on the final fixed pair, in 59.99 seconds, with every one of 102 paired successful acknowledgements (including 13 private checkpoints), actual first-slot GTK Browse and seven exact distinct managed WebPs, three knowledge classifications, four owner updates and one Save, exact fresh whole-record readback and unchanged public projection. `/tmp/native-audit-artwork-knowledge-final/report.json` SHA-256 `3aba16e99883718aff710343027bf3bdc45de92a2c93b217399b04b31f5ea66b`. All 73 historical case capabilities now have successful individual evidence (72 on immutable original baseline plus this combined replacement on fixed pair); a fresh single whole 73-case suite on final fixed native source is running under `/tmp/native-audit-fixed-broad`.

### Fixed-pair early timing dispositions (full run retained)

The exact fixed native pair is `b05a60ef…` / `a14ca565…`. Fresh full-run failures below remain failures of that run; the independent exact targeted reruns preserve original record, privacy, workspace, history and pixel assertions. No application source changed during these reruns.

| Full-run case | Independent strict targeted actual PASS | Why the initial verifier failed |
|---|---|---|
| command-palette | `/tmp/native-audit-palette-checked` (110 successful pairs, 17 exclusive focus frames) | Immediate accessibility state sampled between passive worker phases; bounded read-only readiness and exact phase replace immediate sample. |
| nonfocused-directory-positions | `/tmp/native-audit-fixed-nonfocused-enabled` (56 successful pairs, exact positions and zero pane differences) | Session glyph geometry identical; disabled vs enabled raster paint. Positive exact enabled-paint witness before whole RGB comparisons. |
| comparison-image | `/tmp/native-audit-fixed-comparison-sync-v5` (52 successful pairs, exact MT→DT→MT and Save Layout; held/restored/fresh art equality) | Immediate raster stale; bounded observation while first ACK held, one physical zoom, stable changed directory before one pan. Original two-notch trace retained; no claim of original timed coalescing pass. |
| comparison-record-positions | `/tmp/native-audit-fixed-comparison-record-visible` (90 successful pairs, original exact workspace actions, three comparison panes AE0) | NPC Discard clipped after scroll; explicit visible header reveal and a single physical Discard, no added focus-position writes in actual test. |
| search-pagination | `/tmp/native-audit-search-page-focus` (75 successful pairs, exact 16 queries, first focus admission) | Search result controls guarded during passive worker; fresh exact authority before local focus. No query/Open retry. |
| inventory-page | `/tmp/native-audit-inventory-ready` (99 successful pairs, 14 private checkpoints, exact owner update/two saves/undo) | Add pressed during transient guarded state; existing exact readiness and one real physical Add. |

### Completed fixed-pair full suite

All 73 non-fixture cases completed in the fresh fixed-pair run: **61 PASS / 12 FAIL**, all three shards complete. `/tmp/native-audit-fixed-broad/summary.json` SHA-256 `e45ce19c40268a2527c054bf4688fa73d165a53e1784c55cc9a9c719ffdb9a41`. The exact source binary and all initial verifier hashes are recorded in the shard manifests; verifier-only changes were committed during the run without changing their bytes. Independent receipt audit of all 73 cases: 345 pairs, 133 full receipts, 212 redacted receipt records, 85 retained snapshot files, zero detected issues; redacted entries are not full digest evidence. `/tmp/native-audit-fixed-broad-recovery-receipts.json` SHA-256 `9c1a0bfc9a57a9b7f81a4957afd0f58ef02fea10bbd9a6ecdaab3cbb17462ab6`.

Additional exact targeted passes on the fixed pair:

- Faction membership: original run failed before starting because default Python lacked `gi`; exact same verifier via system Python officially passed 249.5s (`/tmp/native-audit-fixed-faction-system`). Explicit runner interpreter correction.
- Decorative outlines (`/tmp/native-audit-fixed-decorative-strict`): 152 + 15 + 44 successful exact pairs for normal/reopen/adverse, one real physical action per gesture, exact sector controls and raw/pixel/unknown ACK assertions.
- Art-bearing clipboard (`/tmp/native-note-clipboard-art-cancel-strict-1796686590`): one fresh enabled physical Discard and positive panel absence before frozen synthetic selection owner released; 32 exact successful pairs, one NPC update/Save, all image/Undo/Redo/removal/private/fresh checks. No application source change, Cut unrelated.
- Map authoring (`/tmp/native-audit-fixed-map-authoring-cancel`): strict single guarded scheduled cancel with positive exact ghost/control pre-snapshot and canceled/no-ghost post-snapshot; 21 + 68 + 30 successful pairs, exact geometry/three updates/Undo/Redo/save/link/private readback.
- Map-display (`/tmp/native-audit-fixed-map-display-ruler`): 30 + 68 + 61 + 65 successful exact pairs, one guarded Measure tap after actual selected points/visible control; exact **13.250 metres**, all original grid/snap/calibration/fog/held/resumed/raw and public raster assertions.
- Worker (`/tmp/native-audit-worker-held`): actual exact forwarded Play acknowledgement held until complete busy/queued-stop sample, byte-preserved held wire prefix, bounded release before unchanged transport deadline; all five original busy/Stop/drop-refresh/drop-save/malformed-Open assertions PASS. No synthetic response forgery.

All 12 failed cases from the fresh full fixed-pair run subsequently passed independently against the same exact executable pair, with the original full result retained (**61/73 one run; 73/73 individual exact case coverage**). No application source changed during these verifier corrections, and no mutation/record/privacy/pixel assertion was removed. The exact final portable official runner forms subsequently passed (worker 91.24s, map-authoring 161.39s, map-display 250.32s). Independent receipt audits exited successfully; reports retained under `/tmp/native-audit-portable-final/{worker,map-authoring,map-display}/report.json`. The reviewed production source binaries remain identical.

### Native parity branch baseline — comparison artwork

The separate `rust/native-parity` work starts from `9aeb4fe`. The pinned
consolidation debug pair (host `710706472b516d67b3ca370c99bb4652508879bd391ce58fe496201aa10f9f99`,
native `6f1cf9655852b0a3699ae212a1ad4c9f9f3ac1514acdb9c5f0d493f791710c59`)
was used for the fresh baseline suite from a detached checkout. The original
comparison-image failure in `/tmp/native-parity-baseline-results/shard-2/comparison-image`
caught the exact midpoint (+32,+17) of a single physical (+65,+35) pan, not
a changed accepted camera: independent exact RGB overlap registration found
the midpoint and the correct completed acknowledged raster. The verifier
now admits only the exact completed translated overlap while the first ACK
is still held; the unchanged full RGB equality, exact position sequence,
focus, held player, and fresh reopen assertions remain. The same binary pair
passed the targeted corrected verifier in
`/tmp/native-parity-comparison-image-rechecked`; log SHA-256
`89fa3685740bf184b2f6428b3078a3a90cdc62dd96dafca735dd9ea2bd38a62c`,
both the completed inflight and accepted artwork PNGs have SHA-256
`29948ac21555d80123975f34b0c6b051df0433ea7d14d374fb4ee54816a68a75`.
The original failed case remains a baseline failure.

- Fresh parity baseline connected-sessions failed with partial local text
  and an unintended workspace position request before the intended dirty
  check. The first corrected rerun independently hit an enabled Play node
  without its remounted Action interface before dispatch. The verifier now
  observes a complete exact enabled Action before one click, and the exact
  current editable field, committed focus and full baseline text before
  one physical suffix input; the whole expected draft and absence of
  workspace writes are asserted. The same pinned baseline pair passed
  `/tmp/native-parity-connected-admission-rechecked` with all original
  private connected-session, fixed historical visit, typed navigation,
  held-player and fresh-readback assertions. Measurements SHA-256
  `9bd1f4b0eceb53ad869974064c166268b38a106fc87e6b3bdd5a482a40bb4efc`;
  wire SHA-256 `17a1a7f02d41984e07df224e2ae87c72a21fcfb5fab171ce98c6fcf1cebe0f46`.
  Neither original failed run is reclassified as passing.

- Fresh parity baseline image-jobs Stop-during-Start sampled the already
  acknowledged stopped footer, losing the earlier pending-clear witness:
  the proxy's fixed three-second wall delay did not bind Rune simulated
  frame time under concurrent rendering. The corrected verifier holds the
  exact successful Start response until the early tree proves
  `Player cleared immediately. Waiting for authoritative Stop…` and the
  retained wire still ends in Start delayed with zero Start ACKs or Stop
  requests. Only then does it release the response and assert one exact
  authoritative Stop before any job result, unchanged saved package and
  null Live. On the second parity pair (host `647603ea…`, native
  `33daafd7…`) this focused actual scripted Stop case passed in
  `/tmp/native-parity-image-job-stop-gated`. Held wire SHA-256
  `15e6fb143b2337aead009996be08d4cfa468a036a32879822ede9ad1a224b537`;
  early tree `bf2eb047ea95cd2c6e7c08067173da8d4e7ca06895b604105f3141e2810b42b5`;
  final wire `caf6dfa4966d5779bce046e5607275b4078f48e1e0699e2a67a900a534297d12`.
  The original baseline failure remains retained.

### Completed parity-start baseline

The fresh consolidation-pair baseline from detached `9aeb4fe` finished
all 73 original non-fixture cases, **61 PASS / 12 FAIL**. The original
reports, hashes and per-case results are retained in
`/tmp/native-parity-baseline-results`; summary SHA-256
`542e23204bdd86a86a21fd0eaa5b01ba2e10699cf5798e845059ca052f91733c`.
Failures were note-images, deferred-gm-navigation, artwork-knowledge,
npc-reference, local-elapsed-edit, relationships, map-fog,
comparison-image, connected-sessions, image-jobs, public-cards and
hint-fade. The old artwork-knowledge case did not start because the
extracted portal path was not configured; note-images and NPC reference
exhausted inner rendering deadlines, not observed record assertions.
The parity branch later ran the expanded frozen suite separately (see below).

- Hint fade baseline missed the early plateau sample, and a fourth-pair
  rerun caught only two distinct intermediate pixel opacities despite
  exact terminal expiry. Independent inspection confirmed the whole-root
  capture/crop overhead of Pillow's X11 backend. The verifier now uses
  one persistent connection to the private X11 server to acquire the
  exact visible player rectangle, validates depth/format/masks/stride
  and exact RGB equality with Pillow's stable absent reference, and
  keeps all original full-frame outside-region, plateau, three-distinct
  monotonic fade, four-second expiry and held-pixel assertions. Exact
  fourth parity pair passed in `/tmp/native-parity-hint-fast` with
  283 actual sampled frames and 13 distinct intermediate ratios. The
  measurements SHA-256 is
  `cb3c104d67cd2ecdee210c48a896607510c2680dde441d767feb5723863e495d`.
  This is private virtual-X11 evidence; physical display still gated.

- The parity focused map/fog regression retained exact coordinates, two
  acknowledged updates and explicit Save ordering, held player pixels and
  independent persisted data. The independently reviewed same-run wire
  recorder and readiness correction passed on the integrated pair in
  218.93 seconds. Held/Next/Resume exact ledger hashes respectively:
  `62540b66326f752039e7f61fbceb5b16afd1ffc6d3d8edbe7748ca3f6a3d39fe`,
  `5d92eb0fc0c437e85f77a6badf61c5bcbd31e9be625dd74f12c2fa9424ef7581`,
  `abac986d91eb2d8be664766dd5690f6d6bb4839cbe959ebdc747fb7d8fd091be`.

- The parity public-card regression now separately verifies exact Thread
  configure admission, draft/private text and Reveal admission, before the
  existing saved-only staging and paused revocation/readback assertions. All
  normal and uncertainty journeys passed on the integrated candidate in
  242.45 seconds; held output remained exact, no unauthorized publication,
  automatic retry or persisted change on adverse receipts. The completed
  relationship/map-fog/public-card focused report (3/3 PASS) SHA-256 is
  `a3428436571c1dfe1f85b38288feedbcaed7084623f7f3e2850787d7c21cf931`.

- Expanded frozen current run at `95a53b9`, `first-save`: the initial case
  failed before NPC Edit dispatch when the accessible was enabled but had
  not yet published its Action interface. The verifier now observes the exact
  same enabled actionable reference twice before dispatching one click and
  never retries that dispatch. On the same pinned full-suite pair the entire
  first/retained Save, independent fresh CLI and GUI journey passed. Report
  SHA-256 `48957eac753655ea0637ddb7242329a4cec97e08ffd54c01f7256009e3027e7a`.
  The original frozen-suite failure remains in its report.

- Expanded frozen run `nonfocused-directory-positions`: the original case
  missed the local Save Layout confirmation while the serial heartbeat worker
  had not adopted its proxied acknowledgement. The corrected verifier pairs
  exact heartbeat campaign/revision receipts, requires the native elapsed
  label to reflect the acknowledged checkpoint and stable paired counts,
  then dispatches the exact current enabled Save Layout action once. The
  same pinned pair passed the complete independent scroll, retained focused
  draft, exact Save Layout and fresh reopen journey; 10/10 heartbeat pairs,
  all held/translated/unaffected/mode/reopened raster differences zero.
  Measurements SHA-256 `08eacc155dad9b98304310c8379a4827f2439d9ff90fd51d350b9035079f99e1`;
  wire SHA-256 `49baa0fd90acb403ab4d373ffe883b31fc089e7802561c02093929aba7d560aa`.
  The original frozen failure remains recorded.

- Expanded frozen run `private-mentions`: the original failed before
  accepting the staged local mention, with the visible editor still in its
  dirty local state and no backend rejection shown. The corrected no-proxy
  verifier waits for the exact synthetic automatic snapshot (same accepted
  owner, unchanged accepted note, exact whole local note with the selected
  mention), hashes and preserves the same parsed bytes, then observes and
  dispatches one exact stable enabled Apply action. The same pinned pair
  passed exact saved document, inline navigation, private backlink, zero
  namesake backlink, privacy and fresh reopen. Final report SHA-256
  `739eebdb00db9968ff761d165a988535f9c3e0cc54ed62555a2e5f63f71a000c`;
  exact synthetic snapshot artifact SHA-256
  `0ff5226b2886816c15715c9110e50378f600f4a843b0344df751ef0e7e546ec3`.
  Original failure is retained; no mutation was retried.

- Expanded frozen run `creature-markers`: a timed local synthetic instance
  edit was still awaiting confirmation when navigation was attempted, so
  the later map directory row was never rendered. No expected update or
  subsequent marker operation was sent in that failing segment. The revised
  verifier widens only the existing admission intervals and proves the same
  run's review control, accepted revised instance and rendered directory row
  before further steps. Fresh exact pinned-pair rerun passed all original
  synthetic saved-state and private canary assertions, exact wire counts
  (including one instance update and one explicit Save), and readback.
  Wire SHA-256 `4b87f7cc450e4f517416184eb6769d98631b15b8d691c2032444a8a7e6ef9cc8`;
  final tree SHA-256 `678bb9ff0eee0f0752286cc45bb64f3e5cc970fbe001a5b0d054b316ab018bd8`.
  No product mechanics changed; original failure remains recorded.

- Expanded frozen run `location-thumbnails`: all exact thumbnail samples and
  Locate acknowledgement were reached, but an immediate read-only AT-SPI
  negative lookup encountered an object removed during the map view remount.
  The verifier now waits for a complete current tree containing the expected
  page/canvas mount and lacking the old preview keys; only the read-only
  observation retries, never the action. Same pinned pair fresh rerun passed
  all 10 exact bounded requests (49,915–50,467 byte replies), page/scope and
  pixel assertions, unchanged raw campaign and held-player equality.
  Report SHA-256 `ec5a4ac0fb56f3133278aa4b999efaba7e41ccb48bb7c40dd3d47e4a900b2819`.
  The original failure remains recorded; the cache product code is unchanged.

## Expanded frozen 95a53b9 run — original outcomes retained

The clean frozen source `95a53b90d4a5f0828fde48bc27a969f1c7bd33fc`
selected 99 non-fixture cases across three shards and two fixture-only cases
on the separate development fixture build. All 99 non-fixture results were
observed: **89 passed, 10 failed**. The original fixture lifecycle invocation
was terminated at its 600-second deadline, so the workspace fixture did not
run in that batch. The validated original aggregate is **100/101 observed,
89 passed, 11 failed, incomplete**. Do not replace the original report with
later targeted evidence. Summary SHA-256:
`44347158c8ff35066152a54ef129b112e2491444d5e03023fb4c061a321a49e3`.

The frozen debug host/native SHA-256 values are respectively
`a280d669e5ff0503581a2aeba97c43a26989412f72005446a36781281108a248`
and `15e54e0a73a3965cc46f073184e5fa7fb0ec0b005395a6f316d93eefbb2fc23f`.
The separate development-fixture native SHA-256 is
`1189b922be6872e25f2804c4e669c0ca8deef9a83ff9d2372f691e3ec2280f1a`.
This frozen selection predates the additional Item catalog aggregate case;
there is no claim that the current branch registry has passed as a whole.

- `player-links`: original failed to locate the GM permission refresh after
  Play's intentional automatic Presenter workspace switch. The corrected
  verifier observes Presenter, performs one enabled GM-return action, and
  observes GM before authoring; reopen observes Presenter before Player
  readback. Fresh selected-only actual exact-pair rerun passed the original
  selected-card, saved/held, privacy, raw readback and all uncertainty cases
  (`/tmp/player-links-selected-only-retry`; commit `92cd31a`). The new
  directory integration is a separate pending acceptance slice.
- `decorative-outlines`: original before screenshot was an inactive,
  unfocused transitional raster despite the intended accessibility subtree.
  The revised verifier observes the exact player card/title/raster, active
  X11 and AT-SPI focus, intended title pixels, and three identical complete
  captures in succession. An additional local preview admission correction
  waits for exact Armed and selected-point status plus the unique enabled
  Preview action, without repeating a click. Fresh full synthetic exact-pair
  rerun passed all prior assertions, including identical before/held PNG
  SHA-256 `9efacae29a59aa73a7144527591d5bb6f092deca2ec19724d76a9920899e7281`
  (`/tmp/decorative-outlines-settled-point-admission-20261209`; commit `65fe0f0`).
  No product mechanics changed.
- `lifecycle` fixture: original timeout remains a failed case; `workspace`
  was unobserved. The two multi-window fixture deadlines are now finite
  1,800 seconds rather than 600 seconds, and timeout still fails the case
  and stops its batch. No fixture script or assertion changed (commit
  `8c5b56f`). Both fresh isolated tests on the exact historical fixture pair
  then passed: lifecycle in 499.37s (report SHA-256
  `e8b59f194bf563071685611aec6c1b4c36e4cf366b623c09b2824fb211d4cab7`)
  and workspace in 216.49s (report SHA-256
  `4d8ad6e9372cdf9e570c744cb30342f5d415506e2a01c7016c5557cdab73a54a`).
  These are separate clean-checkout retests, not a rewritten original batch.

- `map-fog`: the original final timed journey successfully accepted the fog
  edit, but did not send the second Save. The verifier now allows separate
  observation intervals, with exact rendered unsaved fog status before the
  scheduled Save and saved status afterward; these are timed observations,
  not a conditional dispatch gate. Fresh full synthetic exact-pair rerun
  passed exact fog-then-Save wire order, held and resumed player raster,
  private marker exclusion, saved raw and independent restored camera.
  Final wire SHA-256 `d28dd284e97044e7043770e10b2ea366d0fe2c79c01cf5a096d70680112067f1`
  (`/tmp/map-fog-retest/final-run`; commit `40bdc9e`). Original failure
  remains; no product mechanics changed.

- `local-draft-recovery`: the original focused NPC name field held only a
  truncated prefix after fast typing, before NPC creation or subsequent Save.
  The verifier now observes exact focus and full prior selection where Text
  exists, types once at 50ms per key, and requires exact complete Text before
  dispatch. For explicitly known-empty synthetic fields only, it requires
  the exact accessible label and permits the empty field's Text interface to
  materialize after typing; exact full value is still mandatory before action.
  Fresh full no-proxy exact-pair recovery passed, including original package
  equality, explicit detached review/Save and crash recovery. Report SHA-256
  `05445468fc6635d3e1af35475ffe78139857f060d3556edc50d27ffe89946aa0`
  (commit `71c4623`). Four specialized follow-up cases with their explicit
  known-empty input callsites also passed the same pinned pair: typed Item,
  NPC text, Location dossier and Faction dossier, with exact candidate hashes
  and original source/readback/privacy assertions. Retained reports:
  `/tmp/local-draft-specialized-reruns/{item,npc,location,faction}/report.json`.
  Empty-field accessibility remains a broader product UX gate; no product
  mutation or accessibility implementation changed.

- `public-cards`: original fixed-time journey attempted to select a
  Presenter composition source before the expected control was admitted.
  The corrected GM journey observes the exact source, Save and Thread Stage
  checkpoints and retains all configure/reveal/save/stage counts. Separate
  actual two-window X11/AT-SPI player journeys now admit one action at a time,
  correlate its method-specific receipt baseline, observe exact public title,
  description and spotlight, and sample a focused settled full raster. Fresh
  independent held/revoked and resumed packages retain exact closed wire
  pairs, saved public/raw data and privacy, with no action replay. All original
  GM and uncertainty paths also passed the full default rerun. Final evidence
  `/tmp/native-parity-public-cards-private-final9/evidence` on the exact frozen
  pair; main/helper SHA-256 respectively
  `7500c3aecff9f051525c293cfc1df9c960a99a302d89d703b4abe19b5f75a989` and
  `0d4bbcd5c201a30c0f96e0266f0e437c8a5cb96deb58ce6b8b9320d024b5cbc5`.
  Held PNG SHA-256 `1292cbbcb3c1929649ac8c8c603105d6b1acbe213491cce5fb0a38c067bafd7a`
  matches across the independent before/after runs and the resumed case's held
  captures; resumed PNG differs (`57eab963b53a25813966b3e512d5505a9df6e302e339f9d2b59201167cabf489`).
  Original failure remains recorded; no product code changed.

All ten original non-fixture failures now have separate complete corrected
passes on the frozen pair, and both fixtures passed separate retests. These
are not a rewritten original aggregate or a single all-passing current
regression run.

## Separately frozen 4ae4bae registry — completed original run, targeted dispositions

The current serial registry uses immutable clean `4ae4bae478d7d72d05b0815febe453669f4a062e`, 103 selected cases (101 non-fixture, two separate development fixtures), and exact debug host/native hashes respectively `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf` and `5d8997c550474463df0865195953ea76610cb6536d6258439c1320291845348c`. It runs one synthetic GUI invocation at a time; its original results remain immutable. Targeted corrections below are separate evidence.

- `comparison-image`: original initial screenshot had a transitional darkened/overlapping artwork raster although later unwinding capture contained the exact expected colors. Corrected admission requires exact current GM/artwork scope and two identical valid RGB crops before initial comparison. One physical wheel notch yielded either one or two adapter ticks on separate runs; admit only the observed discrete factors 1.2 or 1.44 from one acknowledged position request, then verify exact accepted geometry and persistence, not a fixed factor guessed from input. Fresh exact-pair full pass retained exact no-motion/cancel/held/restored pixels, position-only delayed mixed receipts, raw and fresh readback. Measurements SHA-256 `ae11af05949589fd417fdfde160aa3221d47b0b920554c427e022627dcf1bf27`, wire SHA-256 `d32824d987141623f9d7d9a7b44a0f58008a6935899efd4c9c6bbe8c3eb757bd`, verifier commit `d161930`. X11 wheel variability remains an adapter observation, not physical input qualification.
- `record-editor-view-positions`: original verifier sent two wheel notches in the taller Edit viewport and acknowledged 480, then expected prior Read offset 240. Corrected proof independently restores exact 240 with one notch, then uses a separate acknowledged input exposure to 480 before typing. The subsequent actual dirty upward gesture settles at 302.75 while retaining exact text/focus, with unchanged held player and raw campaign, exact workspace Save Layout and fresh readback. Measurements SHA-256 `701f31c5cb6593ba9a4a30828dc8fce8cb8a8147665f3560f95cd3df6dcac47d`, wire SHA-256 `241c1994ebe098535f636fd5554ace458eaf5285f40c4c703140fb0853d60ca9`, verifier commit `ca3f22e`.

- `records`: the original archived-map journey did not observe the restored Archive control before attempting rearchive and Save. The corrected verifier waits for exact enabled restoration, admits one rearchive, then observes archived disabled Stage after explicit Save, with closed restore/archive/save receipts and no stage. Fresh exact-pair selected-case pass retained raw lifecycle checks. Report SHA-256 `3d17cd3117cae42d88a2b70ec3c7f925c08b81910e3f70281a741677de582cd9` (retained report path `/tmp/record-lifecycle-map-readiness2/evidence/report.json`), verifier commit `d650c95`.

- `thread-page`: after an acknowledged Undo, the frozen verifier failed to dispatch its second Save during transient worker activity; the thread was correctly restored and remained unsaved. The corrected final single Save gesture waits for a new successful heartbeat and matching elapsed label, stable equal sent/ACK counts for heartbeat/recovery/save, and rechecks the current enabled action. Fresh exact-pair selected-case PASS (117.5s), matched elapsed 101844ms/101s, heartbeat 19/19, recovery 7/7, save 1/1 before exactly one new save. Original raw and held assertions retained. Wire SHA-256 `8e931585467030ea167a24a15669e1bd8b18d157efd226cc76d3d1aa4c673851`, proof SHA-256 `2a7677edbdd091188b8adfc95673e9a497b879ed59470b189ad2a7f16cfb4799`, verifier SHA-256 `a4ed9c1451342f9073dea63a80e1a7975c6f5dd509d39dc4f3be999878267225`. Evidence `/tmp/native-parity-thread-page-final-save-retest/evidence`. No product change.

- `note-continuous`: original Apply had not closed the local draft, and no wire was available to establish whether the action was sent. The corrected diagnostic uses an exact pass-through host child, fresh acknowledged heartbeat, exact enabled Apply and one dispatch, then exact `npc.update` request and successful accepted note ACK before the unchanged read-mode/dirty/held/storage checks. It closes paired request IDs and verifies direct original sibling on reopen. Root actual pass report `d24a45c6f037c4337567b1a1d53a41474281ccea4b2f10917c2dd7c1c77e9fd0`, wire `99a129d2e7874cb7b6b79c5d11393ebdd0cee5c3cec70787f4d980838d04f3a5` (48 successful pairs); the same exact verifier `19f9a2ecb6758976b70878b3ebb6be983e081d369c01c151b8cae0394088a6ae` also passed the separately selected columns variant, report `851a027e10031ed8e6979b574448699ab0fc43f94880a5f0f46884d9d4911a72`. Evidence `/tmp/note-continuous-diagnostic-first/evidence` and `/tmp/native-note-continuous-diagnostic-columns/evidence`. Exact whole readback and held pixels retained. Original uncertainty, not established product failure, remains recorded.

- `note-widths`: the original verifier clicked Save immediately after Apply, then waited for clean state; no dispatch-time wire proved admission. The corrected direct case observes fresh elapsed 22s→27s and exact enabled Save Action before one gesture. All image/column raster, Undo/Redo, held, storage and fresh raw checks passed with exact pair, verifier `a693fd92707e8bc367fac5b56914fd990198f882757c9353638a8419c0c77cb5`, direct report `a7528b4f4b1b27df6a2e94875448042bb6144185e544d188a3546fd13ae3392c`, admission `a286607347d3382376a186bcf40311d799503fb9f3b84f40ac7482a75d3b4bb8`. Evidence `/tmp/native-note-widths-save-admission-retest/evidence/note-widths/evidence`. Outer runner exit2 is preserved: unrelated verifier changed during its global manifest check, so the outer report is incomplete, not a selected-case runner PASS. Independent direct report/raw review is separate passing proof.

- `private-artwork`: original Action introspection hit a stale accessibility ref before dispatch. Read-only ref/interface admission can now reacquire on that exact stale error; the single `DoAction` is never retried. A fresh diagnostic subsequently exposed insufficient focal-step witnessing (saved y=0.1 rather than expected 0.0); the coarse edge-color crop alone could not establish the exact numeric value. Final corrected journey separately observes each 40/30/20/10/0% local step, preserves the original exact saved y=0 and private art/held/raw checks, and passes on the frozen exact pair. Report `b7eb749990d6f1fb79d6162cd4f6b19bcc7aa7b1b628a5e0056bb03d1bad0f22`, verifier `d1d77892d8261fc44df8aecd327cba045347c4840c5a4d2928536f7f8ec54970`, evidence `/tmp/native-private-artwork-focal-witness-retest/evidence`. Both earlier failures are retained; independent final readback and pixel review passed. No product change.

- `session-places`: initial timed verifier hovered composite Map B/pin but never observed selection, leaving Review disabled and Confirm absent; there were no Session writes. A fresh private-profile timed run delays the single choice until after the literal draft has settled, captures exact selected/Review-enabled/literal checkpoints at 8.4/8.8s before scheduled Review at 9.5s, and preserves all original exact raw, history and privacy assertions. These are witnessed timing checkpoints, not a dynamic inter-event gate. Actual direct PASS with 81 successful paired main RPCs (one record, two updates, two planned-place changes, reorder/remove, undo/redo, one Save, no generic session update/capture), exact fresh reopen. Verifier `a19783745a6cbc7b8291a77cd183dd0868d1258589090e2ff04aec9330a7b19a`, wire `8496f725991fc5aa658e7b92126cee1ee8593df7d06271bdcd536378eb4e8ca8`, reopen wire `1a770a90390dcc3af472b22512225a48ef10745c91a40434dcda224a6d50d815`. Evidence `/tmp/native-session-places-readiness-private-retest/evidence`. Independent review approved; no product change.

- `item-connected-sessions`: original GUI journey, held proof and 60 successful wire pairs completed; independent raw open immediately after app cleanup failed, but the same read-only query after teardown found intact clean package. The corrected verifier identifies exact native→Python relay→real `campaign serve` process identities (executable, argv, PPid and starttime) before teardown, then boundedly waits for those identities to exit without signaling unrelated processes or replaying any action. Fresh actual direct PASS with 59 successful paired RPCs, exact four workspace changes, three exact Item backlinks, equal held PNGs and private-negative player tree; fresh raw clean revision1 and stopped/no-live readback. Wire SHA `006c772e549a809fb3e80514785bd45f1406398c1b65baa6f16a5c6fdf0fd14a`, verifier `321107ad78c8e4b73a9d652cc01c6d1934488a45ec151b288e5ef9b78058f7bf`. Evidence `/tmp/native-item-connected-host-teardown-retest/evidence`. Independent review approved; no product change.

- `compound-pin-recovery`: the original preliminary local point-before-Cancel was never observed; later atomic creation and malformed-ack recovery completed with no replay. Fresh corrected private-profile timed verifier delays the single artwork-point gesture to 7.1s, witnesses exact point/confirmation at 7.8s before Cancel at 8.5s and absence afterward, and spaces normal/recovery branches consistently. These are fail-closed timed checkpoints, not dynamic admission. Fresh exact-pair recovery and shared normal variants both passed, with exact raw map/location/visibility, no separate location/map writes, single atomic creation, held Presenter privacy and saved readback; recovery retains private input through refresh/discard (42 closed pairs), normal Undo/Redo (55 pairs). Verifier SHA `c2ea448d98f934d61aac9e85dc5f03c81a80dc61fe9ae2a5defbcefc9d3d2080`, recovery wire `a47f2e4c2fbf9f76edbd9eebb36cd4e25766c109d59b2cf280686dd7031728fe`, normal wire `d90062b8d598af7592154e13281c96bdd66712a0aa626e2ec93244eb23fb1338`. Evidence `/tmp/native-compound-pin-readiness-retest/{recovery,normal}-evidence`. Independent recovery proof review approved. No product change.

- `artwork-knowledge`: original actual run timed out waiting for prepared Location banner Apply after one local Prepare; candidate path/file was exact, but no post-action UI evidence established cause. The diagnostic verifier keeps one dispatch, witnesses the exact visible current slot/path and enabled Prepare Action before it, and captures complete before/after/Apply-enabled or failure trees and PNGs. A first diagnostic-only attempt incorrectly expected the hidden underlying slot button while modal opened; corrected to exact current overlay label. Fresh exact-pair diagnostic actual PASS on all seven slots, first actual GTK chooser, 104 paired successful RPCs, one update for each exact owner, three knowledge changes, one final Save, exact private GM assets/readback and public-negative assertions. Script SHA `7412533409783d3f3b2a9a5bbe2a8f4d2ee10f9357aaea6dc8cfe8c67a6407ea`, wire `244155ddf454f223db13358bb8cc732b3fc9a7478a9ce9877184560d8098acc4`, evidence `/tmp/native-artwork-knowledge-diagnostic-second/evidence`. Independent review approved portable diagnostic correction; the precise original transient failure cause remains unestablished, no product diagnosis/change claimed.

- `public-cards` (current frozen pair): the GM leg completed, then the nested actual AT-SPI helper failed to import `gi` under the runner’s default Python. The corrected registry uses `system-python` for the parent and child; no product or verifier assertion changed. Fresh full direct exact-pair PASS under system Python 3.13: main GM 127 paired receipts (three Saves, two stages), actual held/revoked/resumed player journeys, all three uncertainty paths, exact raw/private/saved-only assertions. Exact main/helper verifier hashes `7500c3aecff9f051525c293cfc1df9c960a99a302d89d703b4abe19b5f75a989` / `0d4bbcd5c201a30c0f96e0266f0e437c8a5cb96deb58ce6b8b9320d024b5cbc5`; runner `1bc97710618681cde65b2b929bc6f1c1ecb98eb2ae81c5a362be933a5a379b70`. Evidence `/tmp/native-public-cards-current-system-python-retest/evidence`. Independent review approved; original failure retained.

- `location-dossier-recovery`: the original direct test observed an enabled retained-review restore offer but no transition after its single Action; no wire established the callback cause. The revised verifier rechecks the unique exact current enabled click interface immediately before one dispatch (retrying only read-only observations), records the ref and index, and never replays the action. Fresh actual Location direct pass on the unchanged frozen pair; exact source before/final readback is byte-identical, the detached campaign contains only the explicitly reviewed/applied/saved dossier values, and Presenter remains stopped with blank selections and no live frame. Report SHA-256 `7cf520e8becd9baa18df9b36e69ab77d1a74d6067180e8159ac7da5e5f77222b`, verifier `32842d4a7b181cece2e0de7a5bdaa8fa66bb5b2a1f2e2339045725eccce95132`, admission `3d60b82368fd954d27e05fa2a12b7a06260b1bdc44d47f84c5aa3fa81b7f63a9`. Evidence `/tmp/native-location-dossier-current-admission-retest/location-evidence`. Independent review approved; no product change and no established original product failure.

  The separate Faction variant on the same shared verifier and exact pair also passed; report `62ed6b4b305acdbbc80d2b168c0ca1b0577f17f848eaf2fb1ec00cea934f9d2a`, admission `dc4d71cc199f3112ebe2468884e518fbced883f673c702e59c6239fa2f31344f`, and unchanged source before/final `2f3beaa599602ae00011c9ef1847816832021fc79ce24c308e516fdf8eca2550`. Distinct detached raw readback contains only reviewed changes, stopped Presenter remains blank, and private GM note is absent from public Faction. Evidence `/tmp/native-location-dossier-current-admission-retest/faction-evidence`; independent review approved. No broader registry claim.

All 101 non-fixture cases in the frozen original batch were observed (88 initial passes, 13 initial failures). All thirteen now have separate corrected direct/selected-case passing evidence. The original fixture workspace passed (285.83 seconds); lifecycle failed its final public-description assertion (471.32 seconds). The validated strict original aggregate is **103/103 observed, 89 passed, 14 failed, complete but not passing**, on the exact development-fixture native SHA-256 `cca3365f3c0b168bb106edc758c38cde9105a2f5f23a0c810654971e90f5db95`. Summary SHA-256 `50a742a58f5deded1fe04bd2a9d634a755d921f9350fa81b0326de839c72e8ef` (`/tmp/native-parity-final-current-results/summary.json`). Do not substitute targeted passes for the immutable original results. The lifecycle fixture has a separate corrected passing retest; this is not a single all-passing run.

- `lifecycle` (current frozen fixture pair): the initial player capture held the old public description even though the separate later GM checkpoint contained the new description. The scripted Resume occurs at source 7.40 seconds (scaled 17.28); its original capture was 18.16 seconds, only 0.88 seconds later, before the scheduled close at 18.71. No ACK trace proves the precise original cause. The corrected resumed-player-only replay is an exact prefix ending with the sole Resume, and observes at 21.02 seconds (3.74 seconds later); no second action or subsequent close is sent in that separate capture. All original GM close/checkpoint/reset/stopped and paused/restored player journeys retain their exact original timelines and assertions. Fresh full selected-case PASS (518.32 seconds, sourceDirty true with exact tracked verifier manifest unchanged), report SHA-256 `4bf6d776b8b0e7de2cd27f945ff6e00c33e559ed22c6bd7681d8bfb3aa99e7f0`, verifier `c53e214b64f3e5cfe2a184be7ccdf2b12c39d8361fdc6d6e2f5b4c9bec3096bb`. Exact generated resumed prefix SHA `b91df89fb6ac8d48a6cbd033de26c6f340038c3b71ad35af510ca5e626042d05`. Paused/restored player PNGs match (`b2cfbeda6a413fb492fee741a7329b76d9751b101597ef788bdc6d9c113be1f6`), resumed differs (`3643d30a43098c0314d387b1cb1e08c5663be6869aaac113cce4ed50c8fe9c80`); all three exact trees contain the permitted name and correct held/new/held public description, no private canaries. Exact independent first/pending/retained package readback and all GM final lifecycle assertions pass. Evidence `/tmp/native-lifecycle-retained-resume-current-retest/evidence`. Independent review approved. No product change.

All 14 initial failures in the complete 103-case batch now have separate passing retests; the frozen summary remains immutable and nonpassing. Latest product stage/full registry qualification is separate and pending.

These corrected actual passes do not change the original frozen reports or establish an all-passing registry.

## Separately frozen fa861d5 latest registry — completed original run, targeted dispositions

The 107-case registry (105 non-fixture and two development fixtures) started from clean, immutable `fa861d50eb67099292f657d1bcb5841ca852e179`, the same product as `30a5f0f`; debug host/native SHA-256 `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf` / `814271e0252870ca451867450cf577b230310400e9cd639436b0325fff0837ae`, development-fixture native `2d4921f0253e5e924e4dbdbb5a9548e8b44f821b07c9bab34a17cd7c6acec65c`. These are separate actual synthetic cases; preserve the original outcomes and record corrections separately.

- `draft-navigation`: the initial Cancel prompt was observed; after Cancel the old condition checked text that was already present while the modal was still active. The second tab transition was not observed; the failure tree retained the original tab, exact draft and cancellation footer. No wire establishes a product failure. The correction requires actual modal disappearance, exact cancellation footer and editor text, selected source/unselected enabled target, unique click and current ref before one dispatch. Fresh direct exact-pair PASS with single admission, retained/discarded local draft, Save across tab/mode/close, independent package readback with exactly the intended two saved descriptions and no discarded draft. Report `130523c65b58aeb92649a4a62f6538d0b0c60b07ce69519a67657243f0733eed`, verifier `8c071d46638ce4b379501c3da7d22b6f87ee35ae289a3403ea187d443baed594`, admission `1985c4ab5f5724c191c76966f8d0fec972d30bad629487799743274f12474a53`. Evidence `/tmp/native-draft-navigation-cancel-admission-current/evidence`; independent review approved. No product change.

### Separate latest optimized-stage thumbnail correction

- The clean optimized `30a5f0f` stage originally passed 13 of 14 focused cases; the `gm-thumbnails` case failed sampling page 9 at transitional accessible bounds y=1543 (expected magenta, sampled gray). The original screenshot includes some exact expected magenta pixels, and the ninth scoped host acknowledgement was successful. The correction observes current exact preview ref/bounds before and after each root capture and requires two consecutive identical valid center samples, preserving the original color tolerance, no action replay. Fresh exact optimized pair PASS reproduces the original y=1543/gray sample with `stableBounds:false`, followed by two y=1520 stable samples of exact expected magenta. All four sample RGBs were exact, 55 matched successful RPC pairs, exactly ten scoped preview requests with 49,915–50,467-byte replies, no forbidden mutations, independent raw source unchanged, held PNG bytes unchanged. Report `0375a76fa5cf9143c21ccbf2b5614c321a516d075ac86823a7aa2c840e3bdeb4`, wire `93e5c632fa1721d9282ae599642b57c1ba56288f23fa347aa7187e3a51a26661`, next-page observations `1f3918fc8ff7826d09474b82fd78f0b59015bd0dbbcfca2aa43811b0f61144d8`, verifier `3076a90c6eac623c2147cb2c47caa354ec40c1773eae78915e00ffb9d9d6f14d`. Held PNG SHA `f487148f7402d374f77a32835b2832fa8fc3df0255489ffcd731857dc676d8c9`. Evidence `/tmp/native-latest-optimized-thumbnail-stable-geometry-retest/evidence`; independent review approved. This establishes an accessibility geometry/raster transition in the test observation, not a thumbnail transport or privacy regression. No product change; original 14-case aggregate remains exit 1 and separate corrected evidence does not rewrite it.

### Separate corrected optimized requalification lifecycle timing

- The fresh 14-case rerun from immutable verifier-only `fd29cb0` reported an initial `lifecycle` failure at the explicit Save clean-state wait, although the original same-stage lifecycle passed. Failed UI retained exact applied edited record, dirty state, held player and GM mode; independent read-only saved package remained baseline. No wire establishes why the single Save Action did not transition. The targeted verifier requires a fresh numeric elapsed checkpoint, exact dirty GM/read/record/status and paused-held scope, a unique same current enabled Save ref/action and unchanged elapsed, observed twice consecutively before the sole dispatch. Fresh exact optimized pair direct PASS, admission elapsed 6→11s; report `7348de1c48b4d5cc81beb500f4475576201634161a2f2b4c44aff32df0417efa`, admission `38b250e9493afe9babed31994404fc73eb2a6798d880a54bb179914d343a3698`, verifier `fb153495637572600f783f61e7b861efada46a1b6c6f4f98af4437bb70ef94e3`. Held-before/after-apply/after-save PNGs all `9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`; exact saved-only Next, changed resumed public frame, untouched second NPC, private-negative player tree, Stop and fresh exact raw/GUI readback pass. Independent review approved. Evidence `/tmp/native-latest-optimized-lifecycle-save-admission-retest/evidence`. No product change or original failure rewrite.

### Additional latest frozen registry correction

- `record-editor-view-positions` (latest frozen registry): initial wheel followed Pause acknowledgement immediately, while follow-up presentation reads/remount could still be active; no workspace action was emitted. Corrected admission waits for fresh successful heartbeat and matching rendered elapsed, exact paused/read and focused zero-offset NPC scope, complete closed wire and unique current scroll viewport bounds containing the original pointer. A separate fresh diagnostic reached exact accepted NPC 480 from two physical notches, then failed the later intended one-notch restore (240); the old passing proof had accepted 240 from the initial two notches. The final deterministic fixture makes NPC and Thread intentional single notches with exact 240 endpoints, Session two separately settled single notches with exact 240 then 480, no action retries. A subsequent actual run completed the entire journey but the old final action list omitted the new intentional intermediate Session checkpoint; the final raw verifier now reconstructs all exact ordered per-gesture and accepted raw position changes, with bounded monotonic per-gesture intermediate witnesses and exact endpoints. Fresh final direct exact-pair PASS: initial NPC/Thread/Session 240/240/480, restore 0→240, distinct input exposure 480, dirty 302.75 and exact retained local text/focus, mode/history/reopen/dock/layout/readback and unchanged held Player. 111 successful closed wire pairs, twenty workspace actions, no owner update or campaign save; raw and stopped/no-live unchanged. Measurements `84ec5f2f2992b87c889351f675142aee0a1c2bcab878fb9d8a51bc83ca7230a8`, admission `58e53e39e0207604ee809124654727d63e8881cb4705bdbbf7e7f2c774298fae`, wire `98701a1987f1ed7e7ac2473fdf02ae77ed334c83404273fdd2b5371dcc94ff71`, verifier `6d5aa438af9c8502ba83eec46672952ac1e00e9a52bffb94da26d9612a143fa7`. Evidence `/tmp/native-record-editor-positions-exact-single-notch-raw-retest/evidence`; prior original/transitional/old-assertion failures are separately retained. Independent review approved. No product change.

- `npc-dossier-art-page` (latest frozen registry): original exact applied owner update and Next-before-save proof completed, but the first Save wait observed no `campaign.save` send after returning from Presenter; accepted draft remained unsaved. The revised ART_PAGE-only actual Save gate requires fresh successful heartbeat with matching elapsed label, full closed successful wire and exact prior Save count, current paused/GM/dirty/read state and stable unique enabled current Save Action twice, then one dispatch and one new successful ACK. Deliberately blocked staged-art Save and non-art variants remain unchanged. A first fresh direct diagnostic omitted the outer state/home isolation and encountered unsuccessful recovery ACKs; it did not reach the Save gate. The verifier now also sets its own private HOME and XDG_STATE_HOME and logs error payloads on failed receipts, retaining that failed evidence. Fresh fully private direct exact-pair PASS: all three one-shot Save admissions at elapsed 77/107/122s, 126 exact successful pairs, one owner update, three Saves, two Undo and one Redo; exact held PNGs all `94598fe75f236d6c31e900737504397b84778f3c6118f7f76658895956283e6f`, exact applied/undone/redo saved artwork, private/public separation, independent saved edited copy and final baseline readback. Measurements `b290c2164f101ebfe0c9be1c6c5339d8666a4a25c6b688e389ab8e8860e1163e`, wire `34c399090f2a10fbe144eb3fe2e5623774eae1868d8eb24ccfb8d189ace0a2d0`, verifier `1658499f32e8ec9bce6c433ea8b13314581ee245fa16e047f1ba6dfa2265000d`; evidence `/tmp/native-npc-dossier-art-page-save-admission-private-retest/evidence`. Independent review approved. No product change or original failure rewrite.

- `session-places` (latest frozen registry): the timed script initially missed the second historical-location correction Confirm (no second visit.update; the exact review remained open), so the later clear-beat control was absent. A fresh conservatively spaced timed diagnostic failed earlier because the initial composite Map B choice was not admitted. Both original and diagnostic remain preserved. The registry now uses a separate actual private-X11 AT-SPI state-driven verifier, with exact active current enabled ref/action read-only admission and one dispatch, exact literal/choice/review/Confirm state, one corresponding request/ACK and accepted row before the next action. It retains the original synthetic archived/stale guards, exact record/note/source/beat/reorder/remove/Undo/Redo/save sequence, pending Cancel and blocked Save, exact whole raw Session and campaign, held public card/privacy and independent fresh reopen. It additionally stages/plays/pauses a real Player, compares the held PNG bytes, then Stops and verifies the retained paused checkpoint and stopped/no-live state. The original timed verifier file is preserved. Fresh exact selected-case registered PASS (57.33s, sourceDirty true with unchanged tracked verifier manifest) after separate actual direct passing proof. Wrapper report `953d2b2d363888c00dd49b3337774a3e311bd037307194c6a195a1d673e92759`, direct report `3a42d2c0b51eb84eca806b11eaeefb7134aafb1033207c6c4541a3455687e1bb`, verifier `45f6062a0f3d856cfcbf4c18f8c8afdfe968a795e08f9a5c486e48c0f88fa0e3`, closed original/reopen wire `94e195d81ef1d931b36d3f4c6b8b661006903468ea33bf2d8df47f204f7fd999` / `f86ac3e9b2b885f0845730d9684e52a25365a37154f1e539d457cd3d89724275` (113/13 successful exact ID-paired receipts). Held PNGs match `07aad460959aad2717302f2b65c54fd145e81cb5b90dc7c7a40f72bfd3e05f5f`. Evidence `/tmp/native-session-places-dynamic-registered-current-retest/evidence`; earlier dynamic admission and stale pre-close wire-count diagnostics are separately preserved. Independent review approved. No product change or frozen aggregate rewrite.

- `decorative-outlines` (latest frozen registry): original normal journey completed; recovery point was exactly selected and Preview enabled, but no `template.preview` request was sent. A fresh recovery-only diagnostic failed earlier at the normal sector Preview, also without a send. Both immutable failures are retained. The corrected verifier keeps physical artwork point gestures and exact selected point checks, but invokes each uniquely keyed current Preview accessibility Action once after complete closed wire, fresh matching heartbeat while active, exact radius/direction/opening fields, and two same-ref/action/bounds observations. It independently asserts the exact request map/shape/point (new physical within original .01 tolerance or exactly retained), revision and returned origin/kind/radial geometry; original raster/raw/held/malformed-create checks remain. Fresh full direct exact-pair PASS with five separate admission artifacts: four normal previews and one recovery preview, precise circle 32/40 and cone 35/40°/110° at exact retained origin (host start345/sweep110), required GM-only pixels and held player unchanged `9efacae29a59aa73a7144527591d5bb6f092deca2ec19724d76a9920899e7281`, exact one create/two updates/one remove/undo/Save and raw reopen, one malformed-create recovery with retained draft/refresh/discard/save and no replay. Normal/recovery/reopen wire SHA-256 `f0288b8abd764b70c2f8709220009373a3984816c300bc4c90566de5d770f51c` / `03af9cafc836edc440cc4ea2e06f3ebcea88610a57b4757c263c0b5ad3b93a2d` / `98b778090a56b717348c6f62c6a628cdb5a906b5927b794f8148fe434a3df1ba`; verifier `0d06ab37c5bf6e26f11457ac68f4e65e42e2e2d47cdb9b02f89cbe798c7ef756`. Evidence `/tmp/native-decorative-outlines-exact-preview-admission-retest/evidence`; independent review approved. This isolates button admission/layout timing, not a core geometry failure; no product change.

- `image-jobs` (latest frozen registry): original `cancel-start` passed, but Scene `scene-cancel-start` never dispatched an `operation.start`; final exact Scene name/path retained, no prepared image and Cancel disabled. The other modes were unobserved in that original selected case. The corrected verifier keeps the six other synthetic fault modes and all shared assertions, but uses a private real X11/AT-SPI helper for the Scene branch (explicit typed synthetic path; picker acceptance remains separate). Its read-only exact current enabled action gate dispatches one Prepare, holds the genuine successful Start response until exact pending UI and one Cancel, observes discard-pending before one release, then asserts one successful Start and Cancel with the exact same returned operation identity, final discarded/no-image state and independent package readback with no scenes. It never replays an action or authors/saves a scene. Early direct diagnostics failed before dispatch due to incorrect assumptions about un-focused field accessibility interfaces; the final helper admits the current editable state and focuses before requiring the exact literal text. The registry uses system Python for GI. Fresh full selected-case PASS, **all seven modes** in 106.13s (sourceDirty true with unchanged tracked verifier manifest); wrapper `cdb4aa5f5979a7981c1985a9e7ee10bcf51ca2c8601ed356d9377716c1eee2d4`, Scene wire `aa08c70addb6771790be86fc082d0dc585a0f362a4e6617a2a736eba2162b317`, admissions `1dd35a17d9e3db0fbf7ffdb44523c9b2d66f104d699f4d91015c1c60612537e3`, main/helper `6bd2fa251e8f91c3ea6e08f53533087c268d387ade9d360b3941869845fdd1b7` / `926e6585f2ed86b0664b5c7f001bb71e33c9637413a20242a6b83fe4be495009`. Evidence `/tmp/native-image-jobs-full-dynamic-current-retest/evidence`; independent review approved. Exact pending and discard-pending states are executable live admission predicates, not separately retained intermediate raster/tree captures. No product change or original result rewrite.

The strict latest frozen original summary is **107/107 observed, 101 passed, six failed, complete but not passing** (summary exit 1, SHA-256 `fe19139cb69e3af9da2a0f2d9b129ecf526517ecb20271a87383790dc83d32df`, `/tmp/native-parity-release-candidate-registry-retry/summary.json`). All 105 non-fixture cases were observed (99 initial passes, six failures); **both development fixtures passed** in the original run (lifecycle 376.93 seconds, workspace 207.03 seconds). Each of the six original failures has separate independently reviewed corrected direct or selected-case exact-pair passing evidence above. This is not a rewritten original aggregate or an all-passing full registry. The separate optimized-stage qualification on product `30a5f0f` did pass all fourteen focused cases in a single independently frozen run; see [the exact stage proof](native-release-candidate-stage-proof.md#third-complete-focused-qualification-all-14-passed). No physical-hardware, real campaign backup, distribution, or legacy-retirement qualification follows.

### Separately frozen 21b9b7f 110-case registry — targeted dispositions

The clean source `21b9b7f` uses 108 non-fixture cases and two development-fixture cases. Its original aggregate has completed (see completion below). Its default-off pinned host is `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf` and native GUI `4de042620eb9ab0bf800f67330fdd6c9a6dea75f3f639dfc1bf4e0491635a4c1`. Preserve all original outcomes; corrected targeted runs are not substitutes.

- `draft-navigation`: the original current run reached its sole physical GM mode click but timed out waiting for observed GM read mode; the failed tree still had Presenter selected. The verifier previously combined AT-SPI window-space extents with xdotool window-relative coordinates. The corrected verifier uses AT-SPI screen extents and a global X11 pointer, checks current enabled ref immediately before dispatch, and records exactly one point and one click, without retry. Fresh exact-pair PASS, including existing Cancel, Discard, Save, mode switch, campaign close and fresh readback assertions; screen extents [1067,238,117,24], point [1125,250], observed GM read mode after the click. Report `c90fad78152ccad9ec9832f9e1efb3aa9f7ef56adcb4eede7b96f96578db2442`, verifier `9b841187c5e2a930d097fe694502982406bb37b181acf7baa1150d5f6420ec18`, helper `fb153495637572600f783f61e7b861efada46a1b6c6f4f98af4437bb70ef94e3`. Evidence `/tmp/native-draft-navigation-screen-coordinate-retest/evidence`. Independent review confirmed one click, retained navigation/readback assertions, and exact candidate identities. This verifier does not mount a Player window and is not a held-output privacy proof. No product change, original failure rewrite, or physical display certification.

- `exact-sibling-lifecycle`: original current run timed out before dispatch while requiring exact elapsed-label equality across repeated large accessibility walks. The failed tree already had exact dirty read-mode text, paused held state and enabled Save; it does not show a product Save rejection. The corrected gate observes two bounded semantic snapshots, rejects duplicate requested keys and any description-field presence, requires the unique enabled named Save and same Action/index, and allows a fresh nondecreasing *observed* elapsed value rather than impossible fixed equality during a tick. Exactly one dispatch. The first corrected full pass and two pre-GM environment failures remain retained; independent review requested duplicate-ID and exact-name tightening, followed by another fresh exact-pair full PASS. Final report `ba594e804024810b99646cb09ab9ba228c2071845270e55d65ea7295245b3803`, admission `e1b25d760f80cc32cb61d92eae56f735abac2b6f9138329229ab6a0fec4e9285` (17→22 seconds), verifier `c7c4aeb68ca1b3abea19b47e08031f5d48202b91732f63e10a29ac799128aedf`. Held-before/after-Apply/after-Save PNGs all `9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`; identical stopped/reopened raw readback `13c5fb31ffac567a52bc743b9ac64753e105b1bca69d5b95aba0b50afd0a91bb`; original exact saved-only Next and resumed public frame, private-negative Player, Stop, and untouched second owner checks retained. Evidence `/tmp/native-exact-sibling-save-admission-review-retest6/evidence`. No product change or frozen aggregate rewrite.

- `item-page`: original current run successfully applied the item, saved once, resumed and undid the rename, then timed out waiting for the second Save request. The final tree retained exact original private item fields, dirty indication, current Undo status and visible Save; no second save reached the host. The verifier now requires a fresh successful heartbeat tied to the exact campaign and displayed elapsed label, a completely closed successful matching-ID wire, exact restored read mode and original fields, and the same unique enabled Save control/action and screen extents immediately before one physical click. Fresh exact current-pair PASS: two campaign saves, one item update, one Undo; 89 successful matching request/ACK pairs. Heartbeat id75 elapsed 95530ms matched displayed 95s (wire expected/accepted presentation revision both 5). First Save's full readback contains edited item; second contains exact original item after Undo, clean, with final raw baseline equal except timestamp. All held/Apply/Save/resume/restored screenshots match `cb272f9a6cb338a460f5c0dcb8554270264c3dea24549e60aa44517e96008b90`. Report `ca522eafe6f5ca1ff3a69903b31e289728c9a176ea7a53263f2701f644fb112c`, admission `ca89999c0b498b9c8bf9aebb35f00e5b504be6ae1646cb70f1923ae1ff73b563`, wire `83113793973e25755c0b28a74a7d97bb5439e5ac8d7ec576ca0c6be3d16618d9`, verifier `c7ff2cdc9d092830dac4e3e86a0c091103dc0186d4ec8896e93aa3b99bc2c7ca`. Independent review confirmed this exact evidence; the heartbeat gate itself checks campaign/checkpoint/elapsed, with matching revision independently observed in the retained wire. Evidence `/tmp/native-item-page-second-save-admission-retest/evidence`. No product change or frozen aggregate rewrite.


**Original aggregate completion — 21b9b7f.** All 110 expected cases were observed: 103 passed, seven failed; complete=true, passed=false, aggregate exit 1. Both dedicated development fixtures failed in this run. The immutable summary is `/tmp/native-parity-21b9b7f-registry/summary.json`, SHA-256 `55e5d50555f60af7eaaf8639a4beb1b731f6101074291d1268789d8ef7edfc95`. Exact fixture native SHA-256 `f0b180ed51e11456916a60990ace3dfb2a236e10f819fb93ff1b99a6a5ead69f`. The failed cases were `lifecycle`, `workspace`, `exact-sibling-lifecycle`, `draft-navigation`, `visible-dossiers`, `item-page`, and `npc-dossier-art-page`. The exact-sibling, draft-navigation and item-page dispositions above remain independent passing evidence; none changes this aggregate.

- `visible-dossiers`: a separate targeted pass on the exact pair retained 85 successful request/ack pairs and unchanged held output, but the verifier's generic action retries prevent claiming a strict single-dispatch pass. Later strict-admission diagnostics were inconclusive. Preserve the original failure report `94b4fbf7b7ad201a8038a607150098681bf4004193f4200c8b02a5f45b695ec1` and separate targeted report `b8c0c67d0fdef7ce5644b82719e9e15a06c2173b96b611fefbb86b6080338ffb`, wire `eb57e949727df88bb17dfa28f1412ef1e47d4fb8f0ca13d4daead3d0d38acd35` at `/tmp/native-visible-dossiers-corrected-rerun2/evidence`.
- `npc-dossier-art-page`: the original verifier timed out before the first Save dispatch, during the exact current control admission; corrected diagnostics have not established a passing full journey on this exact pair. Original report `bb497ac390d74a0f025545c0d7dc90ef66f1b97faa1b98cbdd246858ef8ef9f4`. No demonstrated product Save rejection and no passing retest claim.
- Development fixture `lifecycle`: the pinned Rune script aborted before accessing `description-field` during the second pending-draft edit. Independent review found the script attempted field input 180 ms after the single Edit gesture, without a readiness barrier, and exited before capturing that state; the preceding run had over-budget frames and the first Save evidence was retained. A product failure is not established. Original report `db3fb7bc43052ebdedd82560b73a331b3fdc2c4db9139ebc4d2149727e7ff739`. A fresh exact-pair full retest passed (exit 0) after adding 1.2 seconds before field input and an intermediate same-invocation editor-tree assertion. Verifier `0103af0ab263a9de3fa3c571511720c2f778b5eb7781163123defd4e2b397b8a`; retained log `48039adcd0693e9fdec1ce9eb9df03b3610aa728eb3ebb58e94254a65d440998`, intermediate tree `e3605807551607e757a009bee5b4d66610d58fdc0c36ce33a903f4ec1f7937a4`, resumed player `3632f37467471a33d26dec1c8f1c0799994a6ac423785b7b9fbee39f12d1816c`, stopped GM `e0d060055f907a37f5446b1935aca47622031ae578859cf9225ba3bce0ae551c`. Evidence `/tmp/native-parity-21b9b7f-registry/fixtures/lifecycle-corrected`. Independent review confirmed 19 original and added assertions, retained draft/confirmation, clean raw readbacks, correct held/resumed/restored/stop/reset/blank paths and no private fixture content in Player trees. Debug Rune frame and sibling-identity warnings remain separate follow-ups. No product change or original aggregate rewrite.
- Development fixture `workspace`: the script aborted on missing `layout-pending-cancel` after earlier fixture phases. Original report `0250d9709fb219817f4cb982a7bd89dbcb5dc57b809b0840f0fe266eabf9678b`. The original schedule had not established creation of the named layout before switching; a first corrected diagnostic established the named layout and pending confirmation but captured final GM/Player states before their shifted events. A second fresh exact-pair complete retest passed (exit 0) with a three-second Save-as interval, 2.5-second pending-switch interval, same-replay intermediate tree assertions and adjusted final capture times; all original events and assertions remain. Verifier `a505ae324e7f95f10fb217ccf940c11937d3bf3285cd264e2602d571894a7f5c`, log `47e58ae49365cac5bf0f2e6925cb0853e466b27bcc8c899912e233b3a0afc4ba`, active named layout tree `09bdfc4890b6f644ae6b0f07db1f7ccac1e21f6ddf4fc036e13beaefbd443e87`, pending Keep editing tree `01c60646ba55caff597e10951b53aaf758f2284fcb061ed7c5cf05905468e5a8`, final GM tree `c94abcbaf6f2175f81cb423d5f9ae8335ca0c471a3edbf4e4a1d1b17a32bd2b2`, Player tree `9f6d773b12be4d80a7c95b0b2c2b08f1977677d0c6a33b3939f2d9a764181965`. Independent review confirmed exact active layout, pending cancellation, final public Player privacy, GM/Presenter preview, persisted reopen and original assertions. Intermediate checkpoints are JSON only; final screenshots retained. Evidence `/tmp/native-parity-21b9b7f-registry/fixtures/workspace-corrected-v2`. No product change, no original aggregate rewrite.

These are synthetic GUI results; they do not qualify physical displays, representative owner campaign copies, distribution, or retirement of the legacy app.

### Separately frozen 7387368 113-case registry — in-progress targeted dispositions

The unchanged frozen source `7387368` contains 111 non-fixture cases and two development fixtures. The original registry is now complete: **113/113 observed, 104 initial passes, nine failures, aggregate exit 1**. Nonfixture results were 103/111; lifecycle fixture passed and workspace fixture failed. Independent targeted evidence below does not change its original outcomes.

Exact immutable aggregate `/tmp/native-parity-7387368-registry/summary.json`, SHA-256 `44c3dc21a23ffad719c671bc2b6fd33420b8a22dfb8610bf436e8c6eb08d5c16`; clean source `73873680a3bac1415cc3ff6e9ee28548e0902a4c`, runner `b6970d4ecfe043d008cb3266343cae99bc0022c6955fdb59594b62ef7afb4b05`, host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`, nonfixture native `7b48d568ae42262d43ea676d5e4af9da8cc72eff82e064a306974864071d0d63`, separate development-fixture native `8432b5784d88e5b95d677a3309826d1ec0e39e6268911dee7b9d570e1340d14f`. The nine original failures are workspace, exact-sibling-lifecycle, visible-dossiers, tab-view-positions, hierarchy-navigation, npc-dossier-art-page, compound-pin-recovery, map-fog, and hint-fade. The other eight have separate, bounded dispositions below (including the stated map-fog exit provenance caveat), not an aggregate repair.

The development-fixture lifecycle report `219a4b6bef14c56d4a3a555b6a78db5ccf5d1f305933c9d994d10529534c2252` passed. The workspace report `3bdc8ae53d502fc565da4e55e59b9ab6f14046b90dfdd61a1b76dc31de87292e` failed at `script: no element with key "split-down-2"` after prior scenario screenshots; runner log SHA-256 `44e2fc3deed8b7a8f6b6f140e3bd706297f453debaaca5d0c4011e25cd96bb13`. This final fixture failure remains under investigation and has not been dispositioned by a passing rerun. The separate newer 81298de frozen registry is underway; its results must not be mixed with this original aggregate.

- `exact-sibling-lifecycle`: original frozen case failed after one AT-SPI Apply action returned success but no owner edit transition appeared; failed tree retained exact local text and dirty editor. No host rejection established. A separate narrow traced diagnostic on the exact pair admitted one current Apply after matched heartbeat and ordered successful closed IDs, saw exactly one successful `npc.update` (id28), and an injected read-only inspection of the same live host confirmed exact private note and public greeting at revision2, dirty; no Save. Diagnostic report is at `/tmp/native-parity-7387368-apply-diagnostic-v3/evidence` (proxy, not direct-sibling/full journey; public Player baseline predates Apply). A fresh **full direct-sibling PASS** then retained every original assertion and replaced only the Apply click admission with exact current draft fields, paused/dirty state, newer rendered elapsed, same unique enabled action/ref on two observations, and one dispatch. Report `08ef9db0162a7076de45a08dbc76aef47ed7449c6447b782414d79152501105e`, verifier `3e831e743c7596823f99254124a953e57e05d65f9f44286ba7f8fd46bfd3929e`, Apply admission `cb7f548b51811e1ef9cfc98e0c6ea9ed2ba8173f52577ec8cf1983a2ce9f7531`, Save admission `c5fa1b1da42df763f5bdd3d5895fcb36a31a0069f1f0d6fa65d75faf4aae15d3`; held before/after Apply/after Save PNGs same `9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`, resumed `943e35e8880e44135f869fe1aee83e744260e9d300a132aeb730304cc7d32cbf`. Independent review confirmed exact native and direct host process identities, unchanged candidates, old/new saved-only Next and no private Player content, exact CLI stopped/reopened accepted campaign and fresh GUI reopening. No wire in direct verifier, so one UI dispatch is not independently one RPC; separate diagnostic proves the sole NPC update. The recorded `priorElapsed` is first admitted observation rather than the pre-edit baseline (the code requires both newer than the pre-edit value). Evidence `/tmp/native-parity-7387368-exact-sibling-direct-v2/evidence`. Known debug unkeyed NPC editor warning remains separate product concern. No original aggregate rewrite or physical/owner acceptance.

- `npc-dossier-art-page` (separate newer exact Session-note product `02aa946`): the earlier frozen 21b9b7f failure is not rewritten. Subsequent strict diagnostics failed before Save, including an impossible two-observation token reset and a Prepare admission that incorrectly required the NPC name to appear only once in the entire tree (it is also in directory/tab). A fresh v4 full actual retest passed on the exact separately pinned newer native `ef52d3dd0db23f2bd377635eed5a2f60b11fd9236472baf32fab05f9a0b734f4` and host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`. The verifier now binds the exact selected NPC tab and dossier heading, exact slot/path/active GM held state, fresh matching successful heartbeat, fully closed ordered successful request/ACK IDs, stable current physical Prepare bounds and an immediate prepared/pending witness; three exact one-shot Save admissions retained. Independent review confirmed all 130 ordered unique successful request/ACK pairs; sole `npc.update` id54, Save63, Undo75, Redo85, Save94, Undo104, Save113, accepted revision1→8; other owners unchanged. Independent readback of temporary copies confirmed final baseline and edited complete raw campaign, distinct expected assets, clean/stopped/null; final canonical raw SHA `8dfeabc5de48344aa9aadc8a8be7c76f367251e727b5e330f41eab79a96dcb21`, edited `a6ce4969a6fafa3fbaf3a298fc897f46c260be6ff49e5a32760520624b2c393a`. All 14 independently decoded screenshot measurements agree (`15f02653fef82aa8c0c84702db280d2a53629263cfa15dbb3dc4517aefe1bcf5`), all four held PNGs byte-identical `94598fe75f236d6c31e900737504397b84778f3c6118f7f76658895956283e6f`; Next old until Save, then new; no private artwork or fields in public projection. Verifier `63cea73692982d5b1a2d479ca03bc3de5903b6b8ab85b4614098c1edf8c15336`, wire `65bc30896f35ffb41a02679d93a03452a42842c7d78c94b1c54511cd275cf7c9`, evidence `/tmp/native-parity-npc-art-current-strict-v4/evidence`. Four physical Prepare clicks scripted across canceled/accepted drafts; per-slot files overwrite first-draft admission artifacts so only final two independently auditable; canceled draft witness screenshot retained and no owner mutation. Limited generic retries remain only local slot selection/idempotent token removal, and other generic clicks lack strict heartbeat guard; this is not universal single-dispatch readiness proof. No Player AT-SPI tree retained; synthetic X11 proxy, no physical/owner certification or product Save defect established.

- `visible-dossiers`: original frozen 7387368 case timed out waiting for a local dirty Session navigation prompt after a generic click; exact loop iteration was not logged. 53 successful wire pairs, no target navigation RPC or host rejection, and exact local draft retained. A fresh exact-pair **strict PASS** used targeted current unique enabled controls, fresh matched checkpoint/ordered closed wire, single dispatch and exact request/ACK; retained all original journey checks, logged each prompt and exact scope. Independent review: 89 ordered unique successful matching ID pairs; 19 recorded single button dispatches, all successful (18 exact AT-SPI refs plus explicit single GM mode helper, which does not retain ref); all three pending prompts and Cancels steps7–12 exact Session source/draft, no mutation/query-count change, matching heartbeat IDs48–53. Exact workspace actions IDs35/56/66/71/83: focus11, focus7, focus4, focus11, saveLayout, revision1→6. Five raw campaign inspections independently equal the saved complete campaign, clean detached readback and exact persisted layout, stopped/null Player. All comparison batches preserved exact private values in GM only; Player tree contains no private canaries, campaign/record identity or path. Held before/after PNGs equal `b675dcdadde3a132101913c269201df71806bae8c6c8de42b977b71204852f72` (AE0). Verifier `af75b568804d6370e51e1e878a5ab8d299a8ea83b712f07fb9b16d40d155e4e6`, report `bb9307193ec918f58a82596e8a4151928363921f0fdf4bb82f1480036c842598`, wire `0cc73cb68934bd110820a9e67e49059dd8954d8eeb93d33b5c4a8146603b40c9`, dispatch `df0c1ac00705759567edde68f93d723eca871ec8c3c3581b03660678eb8f0927`, navigation `947002b9e23a47d376d9182f8ecf42f935644a12664253c84311eea3ab0b1558`, readback `b1265eea4255ac07ade2bc1c390db6d2c50a61e60a5c8a676534476302caa41d`, Player tree `dca1e69c9e79530d17dfb9a366137b72547e448ddf19e14e73524461dfbc5995`. Evidence `/tmp/native-visible-dossiers-exact-admission/evidence`. Focus/text/WM/read-release are separate from button count; no explicit empty checkpoint assertion (not recovery qualification). Synthetic X11 relay, no original aggregate rewrite or product rejection established.

- `tab-view-positions`: original frozen 7387368 case failed exact Back raster comparison despite exact retained CT480/ST240 offsets. Nine identical recaptures; difference only the original wheel-pointer hover stripe (one 24px row). Corrected verifier moves pointer away and requires uniform neutral margins and two identical full decoded baseline frames; no mask/tolerance. Early direct retests reached both canonical baselines, then failed second Session focus admission due a dangling full-tree AT-SPI child (not a layout/coordinate failure). Fresh v4 whole retest on exact frozen pair passed with one physical action per current unique control, exact dynamic screen bounds, closed successful unique wire and exact action payload. Independent review: 49 ordered successful matching-ID pairs, workspace revision1→13 with exact 12 actions focus5,setPosition5=240,focus4,setPosition4=480,focus5,Back,Forward,Close5,Reopen5,Split5,Move5,SaveLayout; 14 recorded individual single-dispatch admissions. Session original/restored/forward/mode/reopen/move decoded content SHA `dc1f994f71df0f57420bf9b89f5bdc1e28d17251bc871343da6e396dbcdcc6b9`, Character original/Back `683059fb5ea80d48cbf0768f52f8d607fcdb6939bd3a8df298e90226b96f1914`; held PNG identical `b5120dadb6ee1c87912869155ba14d30a15228762d20a29c14ffabfa98994dbf`; copied package raw SQLite state exactly matches SaveLayout ACK, working/default saved same, layoutDirty=false, exact pane2 order [5,3,4] and offsets 240/0/480. No campaign Save/authoring. Verifier `9e34ba85eb1f83f75e3c170478f6a430f981b7e2a03d4df3e44a091f37b1bc57`, measurements `2819bdefdd1664741d8aad4c8aaaff592a4564c4b46250c06e0bb476dbb4ecad`, wire `f169a4d9ef7536445bfb14980fd33224c7f62d73b1d84ac92ab48cdc638ce736`, admissions `71137ba13db944b9421163a52c7473363d2f145518d8a9868592fb3ab9cb627b`, scoped tree witness `13288bb872ce5f00a121f3ed656d25c99937b777dc11b5a60f333245bbddf88a`; evidence `/tmp/native-parity-tab-view-positions-verifier-v4/evidence`. **Residual accessibility defect:** two fresh full-tree observations returned the exact same dangling child under Characters directory scroll in pane2; current PID/app/window unchanged. The verifier explicitly scoped fallback to structural controls outside that exact content viewport (120 current rows), not an assertion that directory descendants are accessible. This verifies persistence/raster/layout, not complete AT-SPI directory tree health. Investigate separately; original aggregate and failures unchanged.

- **`hierarchy-navigation` (frozen `7387368`, original case 67):** original timed out at the dirty-navigation Cancel availability check (49.13s). Its 70 successful legacy relay pairs and accepted typed private name checkpoint establish that the local draft existed; no navigation RPC or owner mutation occurred. No failure-time tree was recorded, so the precise original cause (lost/stale local input vs another admission guard) is not established. A fresh, independent exact-pair strict retest passed, retaining the original hierarchy paths, duplicate-name selection, search, relationships, collapse, history, exact raw and held assertions. It replaces generic post-dispatch retries with stable current one-shot control admission, a closed exact typed dirty checkpoint and fresh matching rendered heartbeat before the one dirty-navigation click, and exact prompt/Cancel witnesses. Independent review found **95 ordered unique successful matching-ID pairs**, 38 recorded single dispatches (33 AT-SPI actions, four text replacements, one lower-row physical click; deliberate scroll/WM/focus and GM mode helper separate). Private North Twin Harbor name `Twin harbor` → `UNSUBMITTED LOCAL NAME` checkpoint id69 (receipt digest `b0bf46b1…`), heartbeat id70 43176ms/render43s, exact dirty Location and workspace rev15; one Locations action produced Save/Discard/Cancel, one Cancel retained the draft, and no workspace action occurred between prior Back id64 and subsequent legitimate Focus id72 after separate dossier discard. Exact 22 workspace actions rev1→23, restored offset757.75. Complete accepted campaign unchanged and clean revision1 (canonical raw SHA `93920dc8a2e7517fc92224bcb51858ac24b2703c33755df2c679992e3a018e08`), fresh reopen workspace equals accepted final workspace, stopped/live null. Paused Live/Next public Guide payloads unchanged, held PNGs byte-identical `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`. Exact frozen host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`, native `7b48d568ae42262d43ea676d5e4af9da8cc72eff82e064a306974864071d0d63`; verifier `3a6b001bf7bbe5e3061148effb4179b2ac754a54c6de8d026a80973581f862b8`, measurements `1c3f3afbc2059f58d14ea07866ef2d8a34f7d6d1022a3642ae41937f3ddcf13c`, admission `bbd8985b5d57327579f603732b57a927ec0aa0fe42a54e61ef397ce5c74a9119`, prompt `8d83154558feeb597342108800d2a188edc3c83d380e5bb2bc0bda6d216c11e0`, wire `25fe61ac80bead964bd0e9c835d505310d892a15fec35e951b83d4c83d491178`, raw `bdc97078cd19409d62f8871c774bb19a3b6b2462cf490aca8005817df9436d65`. Evidence `/tmp/native-parity-7387368-hierarchy-navigation-strict-v1/evidence`. Synthetic X11 tracing relay performs one independent read-only full inspection; not a direct-sibling launch or physical display test. No retained Player AT-SPI tree or explicit empty post-discard recovery checkpoint. No product change, original aggregate rewrite, or established product navigation rejection.

- **`compound-pin-recovery` (frozen `7387368`, original case 86):** timed native runner exited2 at the second `compound-pin-confirm` (outer exit1, 24.72s). First provisional point (.5,.5) and Cancel succeeded; the second form retained exact name/label, but the second 0.8s arm-to-artwork interval did not produce a provisional point/Confirm. Nineteen old successful un-IDed pairs, zero compound create or Save. A fresh common verifier stretches the one-shot event intervals and requires 11 exact same-run tree checkpoints, including both arm states, both exact provisional coordinates, first Cancel, blocked Save before Confirm, and post-mutation state; no replay or dropped original assertions. Both branches passed on the configured exact frozen host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf` and native `7b48d568ae42262d43ea676d5e4af9da8cc72eff82e064a306974864071d0d63` (pair hashes independently reverified). Recovery: **42 unique matching successful ID pairs**, sole compound creation id22 expected rev1, genuine ACK2 exact child and pin, deliberately malformed forwarded result only once, explicit refresh reconciles accepted change with retained local draft, discard clears, sole Save id35 rev2→3; no replay/separate owner mutation/history. Independent readback from a temporary synthetic package copy equals baseline plus exactly ACK location/pin and expected updatedAt (canonical SHA `f80c30c3e224931b382245f0fade86598c6d4049aba47ba82a5fd607382ef91b`), stopped presentation.live null and unchanged public checkpoint, no private/canceled canary. Normal: **55 successful adjacent sent/ACK method pairs** (legacy normal relay omits IDs; no ID-uniqueness claim), one compound creation, one Undo, one Redo, one explicit Save, no separate location/map/snap/visibility/Presenter mutation; same arm/point/Cancel/local/Confirm gates and exact accepted whole-record/raw/held public checkpoint assertions passed. Corrected verifier SHA `36a74feb9eb69ee9025725f7a509019fba50b0f4b1162dde71230426942503de`, recovery wire `9324b210aaac5ffdfb8417cc24b40eddf299c1fa1fdd41a7db4737f996db2bb4`, normal wire `d90062b8d598af7592154e13281c96bdd66712a0aa626e2ec93244eb23fb1338`; evidence `/tmp/native-parity-7387368-compound-pin-strict-v1/evidence` and `/tmp/native-parity-7387368-compound-pin-strict-v1-normal/evidence`. Independently reviewed; both actual exits0. These remain scheduled interactions with mandatory same-run observations, not dynamic conditional admission or universal timing stability. GM-only synthetic fixture, public checkpoint/raw privacy not Player raster or physical display; candidate paths/hashes verified, not independent retained PID/identity report. Debug frame/sibling warnings remain. No new product behavior or original aggregate rewrite.

- **`map-fog` (frozen `7387368`, original case 92):** original Next replay failed the exact required owner method order because first token Save was never dispatched; token.move, fog.paint and the later Save were successful, no host refusal. Timed local admission is plausible, not established product rejection. Separate harness attempts remain preserved: initial pre-GUI environment failure; next attempt exact four writes but recovery storage error replaced required rendered status; next complete private profile fixed storage and exact Save witnesses but incorrectly scheduled tree captures beyond Next horizon, allowing Resume. Corrected v2 verifier explicitly filters future events at each capture horizon, Next/held after Presenter mode and before Resume, Next tree times within horizon, mandatory exact pre/post token and fog Save state/dirty in Next and final, original order and all raw/pixel/restore/held assertions retained. Fresh fully private X11 run observed terminal PASS after all assertions, with exact configured frozen pair host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`, native `7b48d568ae42262d43ea676d5e4af9da8cc72eff82e064a306974864071d0d63`; each of held, Next, resumed and final has exact successful adjacent owner method pairs token.move/Save/fog.paint/Save, no Resume in held/Next and one in resumed/final. Separate restored camera and public screen/decoded pixels pass. Independent review confirmed source, snapshots and wires, and independent read-only open of temporary copies of saved held/final synthetic packages verified exact moved/unmoved token coordinates, stopped/null Live, held public checkpoint Scout vs Next hidden-marker reveal, dark/magenta decoded WebP and actual held/resumed screen pixels, persisted final camera zoom1.25; source package file hashes unchanged. Independent readback report `da7f542784758917e5f591d87a70afc002c30ae7719afabd5d7d5d83c2d18a6b`. Verifier `830fcc0b3f77f27fa6a2e97ebdd797916c99d7bf022af725f3b0d77f6c9729b2`, held wire `8c906663e65129105fccf9c93ef7fb0984a5eefc162f3bb9a204ad18eac5e069`, Next `78eb53f21af953ba127f2ba8f1fb38588c14e92582387c4478e02b0de7bb35b3`, resumed `7e13d371f40f8a51f677cf8b15e73a7e15b35b6692d2d862cbe2992f18bfa5a6`, final `cbd88e4422ac7b31910f6afc201c33291d10570aa648e7941f79323340203ac3`. Evidence `/tmp/native-map-fog-admission-rerun-v2/evidence-20261209-004`. **Provenance caveat:** agent observed final terminal PASS and tool completion, but did not retain numeric exit or stdout artifact; retrospective receipt outside the evidence tree at `/tmp/native-map-fog-admission-rerun-v2/attempt004-observed-tool-receipt.txt`. Independent copied readback and file review support bounded acceptance, not a captured registry exit0. Legacy relay omits IDs, timed checkpoints are not conditional dispatch gates, no universal timing/physical qualification or original aggregate rewrite.

- **`hint-fade` (frozen `7387368`, original case 96):** original 13.85s exit1 had only two distinct measured intermediate levels despite continuous alpha implementation, long observation gaps in the fade window. Exact unmodified verifier/pair/source independent fresh private X11 rerun passed (45.79s, exit0), 340 samples, 23 partial observations and 14 distinct rounded levels within strict intermediate range; partial 3.551–3.988s, measured alpha near .992 at3.551, .889 at3.582, .787 at3.633, .638 at3.704, .464 at3.806, .274 at3.876, .187 at3.921, .080 at3.988, absent after4.05. Exact held opacity .5607468, Pause then stage Inventory kept pixels identical, Resume expiration, immediate Dismiss and Stop closure all passed. Independent review confirms unchanged source `73873680a3bac1415cc3ff6e9ee28548e0902a4c`, host977b/native7b48, verifier `684e86d1c79de7a6e9d5fe33dc43c11e14ef2ebf41f1c4511a6c7f91f12ce469`, runner `b6970d4ecfe043d008cb3266343cae99bc0022c6955fdb59594b62ef7afb4b05`, wrapper `bb647a5bcc06510b2571744a49fc6ef58afbbc19437248dbc185900e3a4db44a`, measurements `ccc1d7a7f5ff36ff314f21ccfe052169d05cc51d2772eedd802f27a42d6b7e86`. Evidence `/tmp/native-parity-hint-fade-rerun-7387368/hint-fade/evidence`. No threshold or product change. Intermittent cause of original sparse frame observations is not established; no physical monitor/performance guarantee or aggregate rewrite.

### Separately frozen 81298de 119-case registry — in-progress targeted dispositions

This exact clean frozen source has 117 nonfixture cases and two development fixtures. The original registry is still running; independent scoped reruns do not rewrite its original outcomes.

- **`keyboard-split-retention`:** original case exit 1 (85.1 s) after the first retention Right key's acknowledged `workspace.apply` at revision 13. The verifier's read-only ratio poll asked GetInterfaces then GetAll(Action) on a transiently remounted AT-SPI object, raising UnknownInterface; the original `wait` did not catch GLib.Error. The corrected verifier retries only complete read observations inside the original deadline, records the transient exception/outcome, and leaves all input outside the loop. Fresh exact frozen debug pair exit 0, including the same UnknownInterface independently observed once and recovered on a read poll. All original exact assertions retained: four retention keys each one ACK, same handle reference and focused state, workspace revisions 13–16, live ratios exactly matched ACK within prior tolerance (.08797583, .18797582, .06797583, .93202418), reopened max .93202418, stopped unchanged Player. Independent review confirmed 36 successful matched pairs (one campaign.open, 15 workspace.apply, other reads), no Stage/Play/Pause, record update or campaign Save. Exact host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf` and native `a61d50aeb706931fa33ba78d3236fd90e20f4e247a933d0bb561dc76c7e81075` unchanged before/after. Verifier `b25e10530d006aec6a7d79d1782d7f1470c4e2609bddecff5f87573b1aed4bab`, wire `7c2dde6b51155414eacdd63e2b3481a41cf868994fd82997dea95b0ebd13847f`, recovered-error log `16deac06c85f5532d6f654f738ced0d63529395b658b3abd45c1075f619650be`, focus trace `dc6e766e206512bae151ed7aaddfcc2d88e4771f0370051b874c546018ce71c9`, reopened readback `b61f406e986a2fda5424d85328188b7ec43460c1c4f930706b0b33c95b3b98d8`. Evidence `/tmp/native-parity-81298de-keyboard-readretry/evidence`. The original failure remains immutable, and the result does not establish universal AT-SPI timing/physical accessibility or full current-registry acceptance.

### Frozen `81298de` continuous-column explicit Save readiness

The original registered `note-continuous-columns` repeat exited 1 after
`npc.update` was acknowledged, with an unsaved indicator. Its wire contained
no `campaign.save` request or ACK while recovery/heartbeat work was active.
The original aggregate remains a failure, not a pass. The corrected verifier
waits for the current host requests to settle and the exact enabled Save
control, dispatches once, then requires the uniquely matching successful Save
ACK before checking that the native indicator is clean.

The fresh exact-pair selected columns journey passed independently: native
`a61d50ae`, host `977b478b`, verifier
`c0bf0bdb49435a39ad5af846e7433e0630bbeb8a380d9cb4e65dee071fd981d6`,
report `1fff9ae2ef8da6416a4f5cd5b0bc612492f8321cf40b4777506808148e838710`.
All 50 requests have unique matching successful ACKs; Save ID 38 used
revision 2 and returned revision 3, the same synthetic path and `dirty: false`.
Independent raw readback after Stop and reopen matched the exact expected
column edit, preserved opaque and explicit-false nodes and the unrelated NPC,
and was stopped with null Live. Held Player raster equality remained exact
and trees contained no private canaries. Wire SHA-256
`2021e5303869afedd81853427900c843c30c396fa57a59ebd5814858c78b477e`.
No product binary changed. Evidence:
`/tmp/native-parity-81298de-continuous-save-v2-actual/evidence`.

### Frozen `dea4cb2` map pager registered-repeat geometry

The initial exact selected proof passed, but the clean registered repeat
failed because mounted accessibility keys did not track actual visible list
geometry and the top/bottom controls could not all be visible simultaneously.
Subsequent diagnostic attempts remain separately recorded as failures; they
are not a replacement aggregate. The corrected verifier collects the complete
union of fully contained page rows with exact captions, detects real geometry
movement and bounds repeated stalls, uses visible list wheel anchors outside
every mounted map canvas, and separately witnesses the top toggle and bottom
disabled confirmation controls for the same selected tab. A read-only relay
readiness check accepts an empty procps child list only while the native
process is alive. No semantic action is replayed.

The exact executable-pair repeat passed (host `977b478b`, native `5ab9d58b`,
verifier `c07acfe56644d7bb15a9d02558a9278eccd4e4116de05907e92a48e7051a4eb6`,
report `9e5334543dd7d56477443fe483a8ef0c3e7a5bd005c4df7c698981c1c3644eb5`).
Independent audit confirmed 53 admitted actions, 179 uniquely paired
successful requests, one map.update ID 134 (revision 1 to 2), one explicit
Save, exact late duplicate location and destination IDs, retained witness
pin and 264 maps in raw readback. The three pending negative witnesses
prove discard, cancel and applied absence on the same source tab.
All four Player trees contain no private canaries and four PNGs are
byte-identical. Wire SHA-256
`0f74c97d19fc0e84428bb07df1ee88b95fca549763d456a9813e083291d7d7fd`.
Evidence: `/tmp/native-parity-dea4cb2-map-pager-v8-exec-actual/evidence`.
This is a focused regression correction; no product binary changed and no
full registered-suite pass is claimed.

### Frozen `81298de` private artwork repeat

The original registered repeat timed out on prepared faction banner Apply.
An intermediate diagnostic repeat instead timed out on the 30-to-20 percent
focal crop transition. Neither failure captured enough action/completion
evidence to establish a product worker or input failure; neither is
reclassified as passed. The corrected verifier scopes exact Default/numeric
focal labels to the NPC banner panel, records one input and post-action
receipt per step, and verifies exact current banner path/slot and one Prepare
dispatch followed by the accepted local preparation. The 30-to-20 percent
step uses a physical pointer click only after exact control geometry,
GM window focus, and lack of overlap have been established; uncertain
dispatch is never replayed.

A fresh selected run passed on the exact frozen native `a61d50ae`, host
`977b478b` pair, verifier
`c6319f226663fc4bddbd1cbf95fcb7f51520b5bb97ea9f8073d0bbbd174fb334`,
report `5d1c277718f5982945df8f018211894e943c3bfa0ad7518891a20fa5d89fe460`.
Independent review confirmed six single-dispatch focal transitions with exact
receipts (including one physical 30-to-20 percent click), one Prepare input
and resulting 150 by 70 pixel draft, all thirteen screenshot hashes, held
Player equality, saved crop `{x:0.5,y:0}`, unchanged public artwork and
distinct persisted private faction banner, and fresh GUI render/readback.
Focal timeline SHA-256
`35e5e45a7525fd0fa223b4cd7511b7dded61816330da0c13e99e1d46850acf42`;
Prepare observations SHA-256
`5be13a0d3652fd43bde9d27b57842b3e01e83f0b3290a4ac0e9cd539afeb6daa`.
Evidence: `/tmp/native-parity-81298de-private-art-diagnostic-v3-actual/evidence`.
This is synthetic private Linux X11 UI input/rendering and independent CLI
readback, not an ID-correlated host-wire or physical projector proof.
No product binary or original aggregate result changed.

### Frozen `7387368` dirty named-layout switch — bounded direct journey

The historical static development workspace fixture remains exit 1. A
separate strict actual X11 journey on its exact development fixture binary
`8432b5784d88e5b95d677a3309826d1ec0e39e6268911dee7b9d570e1340d14f`
and host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`
completed the GUI portion with verifier
`8926e9aad196ffe06ea06547f05a14935d14c882bb23437c4fff144b63889072`.
Its final readback subprocess used the wrong CLI framing and exited 1;
it is not a whole-verifier PASS. Fresh independent read-only `run` and
ID-correlated `serve` readbacks against that same closed synthetic package
then matched and established the held result.

Independent audit found 49 ordered unique paired requests/ACKs and exactly
two expected unsaved-layout switch rejections (31,34). The nine authoritative
workspace actions are Open Mira, Save Default, Save As Session Run, Open Ivo,
rejected switch, Keep editing, rejected switch, Save and switch, and reselect.
Keep editing's full successful ACK equals the preceding dirty state; the
saved Session Run retains Ivo and is clean when reselected. Stop ID46 and
Close ID49 succeeded; no authoring mutation occurred. Fresh raw campaign is
identical to baseline, workspace is clean on Session Run, and Presenter is
stopped with null live output.

Both held Player PNGs match SHA-256
`3fd3a2b001699688bde9c22f7b2d9acd40feac74df804e577d25e2838dab8e1c`.
The exact Player root (name, role, ref and process ID) changed only its
window-manager ACTIVE and FOCUSED bits; all other tree rows and state bits
are exact and private markers absent. Raw trees are retained; this is not
unqualified byte-identical accessibility-tree evidence.

Wire `47a415177798fce222d5c9070ea654fb5e7d49b64306d1b2a95358371561b5a7`;
fresh serve readback
`edeff331d90bf959dfb5e09d6146715aa4469a42905c092838a03cf1ef1868e9`;
journey receipt
`370aadb77f862a7cc21537b745fa3ca6fe0989228bae1f357d921761102a4a82`.
Evidence: `/tmp/native-parity-7387368-workspace-dirty-switch-v16-exact-fixture/evidence`.

The subsequent fresh verifier with corrected CLI mode exited earlier:
the historical layout-name field received only the literal prefix
`Sessio` during heartbeat activity, and the verifier correctly did not
dispatch Save As. This is retained separately rather than replaying input
or claiming the historical aggregate passed. The current candidate still
requires its own workspace regression qualification; this historical
synthetic proof does not establish current input behavior.

### Frozen `81298de` Location thumbnail scope transition

The original registered case completed the settled first/second/next
thumbnail image checks but timed out on switching to the other same-name
Location. Its wire had no accepted second workspace focus or other Location
read. The corrected verifier admits the exact current visible tab after
settled host requests, verifies GM X focus and unobscured geometry, and
makes one physical click (or one exact AT-SPI dispatch only if physical
admission cannot be established before any action). It requires one
matching successful workspace Focus request and exact subsequent Location
read. No uncertain action is retried.

Fresh exact-pair selected run passed on frozen native `a61d50ae` and host
`977b478b`, verifier
`6bdc57ba129e82edddb9133c84d59b5fc142e1b47c435b530931d53d6b51b285`.
Independent audit found 58 matching successful wire pairs, ten bounded
thumbnail requests, exact target tab and Location acknowledgement after a
single guarded physical click, four stable paired preview image
observations, byte-identical held Player PNGs, and exact unchanged fresh
raw campaign. All original page, duplicate identity, privacy and Locate
assertions remain in place. Report
`d12fb50a2d1d9ac6cb48578ca7607d5403561dd144837d85c040457c73d6d594`;
wire `3097afab670dacfa4a62680478cc21f7d4ed2cc6c82d6f7bd86690492e5b24b2`.
Evidence: `/tmp/native-parity-81298de-location-thumbnails-strict-actual/evidence`.
The original aggregate failure remains unchanged; no product binary,
physical projector or owner package qualification claim is made.

## Separately frozen `81298de` 119-case registry — completed original run

The immutable original run is complete: **119/119 observed, 109 passed,
10 failed**, aggregate exit 1. Source
`81298de27320a1726523852626cac1addcb98b96`; exact non-fixture native
`a61d50aeb706931fa33ba78d3236fd90e20f4e247a933d0bb561dc76c7e81075`,
development-fixture native
`8785e7b28b0b23b45cc2d07861c7387f8ea99e66912691f7e83115d8a9ed731b`,
common host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
Summary `c05b9a11e55dd9828935352d56faa6f02a918294224395006546d23af3753160`;
evidence `/tmp/native-parity-81298de-registry`. The 117 non-fixture
cases include 109 initial passes/eight failures; both separate
development fixtures failed. These are original results, not rewritten
by any later isolated retest.

| Original failure | Independent diagnosis or separate disposition |
| --- | --- |
| keyboard-split-retention | Corrected separate exact current-scope input proof; original failure retained. |
| note-continuous-columns | [Exact continuous column editing](native-continuous-column-notes-proof.md) separate settled Save and raw/held proof passed. |
| private-artwork | [Private artwork](native-private-artwork-v28-proof.md) separate exact transition, crop/banner and held-output proof passed. |
| location-thumbnails | Separate exact guarded current Location navigation proof above passed. |
| creature-recovery | [Dynamic actual X11](native-creature-markers-proof.md#dynamic-actual-x11-uncertain-acknowledgement-regression) passed on frozen pair and registered selected case. |
| creature-markers | [Dynamic exact identity and historical marker lifecycle](native-creature-markers-proof.md#dynamic-actual-x11-creature-and-marker-lifecycle-regression) passed on frozen pair and newer optimized pair. |
| image-jobs | Original six non-Stop modes passed (including the separate Scene helper proof) then failed before the held Stop/Start setup reached New map. Dynamic admission subsequently identified an unrelated image-preparation cancellation after authoritative Stop. The [exact logical map-image scope correction](native-image-jobs-proof.md#sticky-stop-and-the-exact-unrelated-map-image-owner) passed focused and full Rust checks and all seven actual image-job modes on the corrected product; original frozen failure retained. |
| map-display | Fixed-time original calibration stopped at one local point, no calibration/measure RPC, and later ruler control absent. The [settled actual map display journey](native-map-display-dynamic-proof.md) separately passed exact Stage/Play/Pause/configure/calibrate/ruler/fog/Save/Resume/Stop and fresh raw readback on the frozen pair; original failure retained. |
| lifecycle (development fixture) | Actual Apply accepted but fixed-time Save was missed in paused GM capture; committed WAL/GUI evidence retained old saved description, correct old Next, while separate resumed/other captures saved revised description. The [settled actual lifecycle tail](native-fixture-lifecycle-dynamic-proof.md) separately passed the full, paused-prefix and ordinary-restore journeys on the exact frozen development pair; original failure retained. |
| workspace (development fixture) | Original script exited with missing `split-down-2` before that semantic step; [complete dynamic actual development-fixture workspace lifecycle](native-workspace-fixture-dynamic-proof.md) separately passed all four scoped journeys. Original failure retained. |

No whole-current or physical/owner-copy release pass follows. The newer
combined [optimized stage](native-a568047-optimized-stage-proof.md)
and separately verified focused product slices have their own pair and
evidence.

## Complete frozen 22671de registry

The [independent exact 133-case audit](native-22671de-final-aggregate-audit.md)
records 126 passing and seven failing results, no missing or timed-out
runner results, and both registry/summary exit 1. All seven have separate
passing, independently reviewed and committed targeted retests, including
the actual release Search replacement. The original aggregate remains
complete and nonpassing; subsequent product changes require separate
qualification.

## Separate exact 7d31314 current-registry corrections

- **Workspace fixture (case 2):** the original focus action emitted no host
  request after Save as; the [separate corrected exact fixture retest](native-workspace-fixture-dynamic-proof.md#exact-7d31314-current-registry-workspace-retest)
  passed full physical layout/draft/held/raw evidence. The frozen case stays failed.
- **Records (case 29):** frozen offscreen replay found no `draft-nav-cancel`
  after the fixed 0.5 s dirty NPC navigation interval. Exact prior reads and
  automatic recovery ACK were observed, no archive or NPC update. The
  separate timing-only verifier preserves the one disabled Archive tap,
  one navigation and Cancel, shifts the later action suffix, and leaves
  all original proof assertions, other branches and mutation counts intact.
  Passed on the exact [7d31314 nonshipping replay pair](native-7d31314-optimized-stage-proof.md).
  Independent review checked five complete branches and 186 ordered
  successful method pairs (not JSON-RPC ID correlation): archived NPC 40,
  explicit delete 31, directory 49, map 45, definition 21. Archive-first,
  Restore, two explicit delete previews with Cancel then one confirmed
  permanent deletion, separate Save, map active/archived staging guards
  and historical definition backlink were verified. Fresh in-process
  readback checked exact record lifecycle and unchanged baseline Presenter
  Live/Next; no separate Player window or full raw whole-DTO equivalence
  is claimed. Captured logs have no targeted identity warnings. Evidence
  `/tmp/native-parity-records-timing-only/evidence`, verifier
  `aa231d7a3e8e10167cf121f4440f55d0c4b0dc58c3765c9aef45a4bb3e4a5d8e`,
  NPC wire `e516f8456aa22d64d7dbb7cba4303a3dd0623b7c147d6d968a94882da5577c98`,
  delete `e754d1f82a77b3ad2ba4c7ab5c1b4d163395a903f9383a397cfe408c58f5c149`,
  directory `8bc7a7bfbfef55a6a1a407b3c58e46b23d5662896ee78d4a47407a2e88495d2b`,
  map `fe937b9cd22deb612b1febe6c821a471537bb8405cd96d44c6d77ebe483ec94b`,
  definition `b42ff13e968a5d7290df32fe0be112ba4b7444b93ca1a6f9c6cf1888bb90dc2c`.
  The original frozen failure remains separate.
- **Session Places (case 59):** the original actual run had the exact
  `Draft: clear planned place.` form and enabled Review but no review panel
  after one local Review dispatch. No beat mutation was sent. The separate
  strict admission checks the exact current accepted Session/visit correction,
  selected owner, recovery, newly acknowledged paused heartbeat and two
  current unique form/control observations before one Review. It does not
  repeat Clear or Review. An isolated setup attempt failed before GUI with
  a missing helper import; the v2 full journey reached raw readback but its
  verifier heartbeat floor accidentally shadowed the raw baseline. V3 only
  renames that variable, retaining every original assertion.
  V3 passed exact optimized 7d31314 release, independently verified 103
  original and 13 fresh exact ID-correlated successful pairs, one Clear and
  one Review, exact correction/readback/recovery/heartbeat then clear-null
  and set-Map-B beat operations, correct visit note/order/removal/Undo/Redo,
  one separate Save, unchanged rich/private data and historical links,
  stopped/null fresh reopening and byte-identical held Player trees/rasters
  without private canaries. Evidence
  `/tmp/native-parity-session-places-clear-review-admission-v3/evidence`:
  verifier `b39e6ad7527ed7f35b8c035a03c3babad53d55d8bb00240d86fbc1cb80eaf8cb`,
  report `3047780788fc496dcad9e009c808d4b97d674d1c6650879878185d11618ecd10`,
  wire `2d742cce7f6f1370ee2d77ae25645fe8a5d08b62316ce197d7a00255f33d753c`,
  fresh readback wire `b081816a08a8c9ced34dd01379a8c1e2260c1fce848d08d115a65fb0f4bade24`,
  exact Review receipt `6be1a66409aad4ba16670bf65f340a824340f646de5fadd58eb06d79e6584498`.
  The original and intermediate failed results remain separate from this
  passing synthetic X11 retest, not a physical projector qualification.
- **Location/Faction dossier page (case 82):** original actual verifier
  observed the exact enabled Location banner button but its snapshot lacked
  an Action interface, so it stopped before dispatch. V2 waits for a unique
  exact slot ID/label/role/Action, two matching current observations and
  final revalidation, checks zero unexpected owner writes, then dispatches
  once. It removes the prior local retry for artwork-slot openings; existing
  local retry behavior for other controls is unchanged. An initial candidate
  was canceled in the queue before GUI after source review caught a timeout
  argument error; v2 uses the correct numeric wait defaults.
  Separate exact optimized 7d31314 v2 PASS: independent audit 131 successful
  ordered method pairs, six deliberate slot openings, exact one each Location
  and Faction owner update, Undo/Redo and explicit Save, held/Next privacy
  and byte-identical held Player rasters, full independent in-process raw
  campaign equality and managed asset bytes (fresh raw not separately
  serialized). Native log empty; no physical acceptance implied.
  Evidence `/tmp/native-parity-location-faction-action-admission-v2/evidence`,
  verifier `cbf5d5e25d2a159cf3b4b53622df1c27b73af712bb37051d5b1ce971e436a90f`,
  wire `95724955ba774424a55b4df3d0535e79ca514ecf3e4c195b49b5a9436edbca53`,
  measurements `cd852ce8b5d13c142c3043ca30e03618ba48a46400dea3646f0a206f18c5b9d7`.
  The frozen original remains nonpassing.

The [complete independent 7d31314 aggregate audit](native-7d31314-final-aggregate-audit.md)
records all 133 original reports (129 pass, four fail), all four separate
passing exact-pair corrected retests, all seven previous frozen failures now
directly passing, and no targeted identity diagnostics in 889 captured logs.
The original aggregate remains complete and nonpassing.
