# Independent native requirements audit

**Scope:** migration evidence through PR #1 and the separate consolidation branch; approved product requirements in `docs/`,
with the current Rust/Rune architecture and owner decisions taking precedence
over historical React/Tauri/Blood technology prescriptions. This is a living
evidence register, not a declaration of release readiness. Original campaign
packages and the legacy application are preserved.

## Status rules

- **PASS:** exact requirement covered by a named source check and observed result
  at an identified revision or binary pair. Historical PASS is explicitly labeled.
- **FAIL:** missing implementation, failed acceptance or incomplete approved
  behavior. A partial implementation does not constitute PASS for the whole row.
- **DEFERRED:** approved deferral, or a proposal outside the approved scope.
- **NOT-TESTABLE:** requires an unavailable platform, actual presentation host,
  representative owner-provided backup, or other missing prerequisite.
  This is not a pass.
- Evidence is synthetic unless explicitly indicated; no testing the only original
  campaign. Independent private X11 output is not physical projector proof.

The detailed audits retain domain-specific wording; **Verified synthetic / Verified bounded slice / Implemented with exact evidence** means PASS only for that exact slice, **Partial / Open / missing / incomplete** maps to FAIL for the full approved requirement, and proposals and unavailable external gates map to DEFERRED and NOT-TESTABLE respectively. Historical results never imply a current combined pass.

## Independent audit sections

| Area | Requirements sources | Detailed evidence |
|---|---|---|
| Requirements authority and decisions | product readiness and feature documents | [Scope and precedence](audit-requirement-scope.md) |
| Architecture, core, portable storage and recovery | backend architecture, core plan, data model, owner decisions | [Core/storage](audit-core-storage.md) |
| Typed RPC, CLI, diagnostics, nonfunctional and distribution | core plan, headless acceptance, Linux distribution | [RPC and packaging](audit-rpc-packaging.md) |
| Campaign records and GM preparation | NPC, factions, locations, items, inventory, sessions, threads | [Records](audit-records.md) |
| Workspace, keyboard, rich notes, accessibility | UI/UX, visual notes, owner draft decision | [UX and workspace](audit-ux-workspace.md) |
| Fictional tabletop atlas and visualization | map requirements, maps, image import | [Atlas](audit-atlas.md) |
| Player-safe projection and privacy | player presentation, NPC design, owner publication decisions | [Projector](audit-projector.md) |

## Phase-level matrix (whole requirement groups)

| Group | Status | Why / acceptance gate |
|---|---|---|
| A1–A3 portable core and lifecycle | PASS — synthetic scope | Direct typed host/CLI, exact package ownership and historical synthetic schema compatibility; owner-original compatibility remains separate. |
| A4–A7 recovery/history/RPC/CLI | FAIL — remaining parity | Exact A/B/C copy/review and separated history verified; complete local rehydration and remaining draft/headless parity require follow-up; the current 142-method schema consumer validated 397 successful replies on the current optimized host; NPC, Location/Faction and typed Item local rehydration have narrow passes, not general editor recovery. |
| B1–B10 records, draft, images and notes | FAIL | Bounded owner editors and private projection verified; continuous editor parity and specific missing navigation/specialized surfaces remain. |
| M1–M10 fictional atlas | FAIL | Core and native bounded visualization/storage verified; full native UX and exact performance coverage remain; exact historical map-display and map-authoring both passed strict fixed-pair and final portable official reruns. |
| D1–D7 projection | FAIL — full acceptance | Independent synthetic Live/Next/Pause/Resume/Stop and temporary spotlight pass; remaining detailed display/UX and physical monitor gates. |
| E1–E5 native workspace, shell, accessibility, packaging | FAIL | Native layout and interaction evidence exists; complete shell, editing and distribution acceptance remain. |
| Physical Linux presentation host and representative owner backup | NOT-TESTABLE | No actual hardware or owner-provided backup present in this workspace. |
| macOS/Windows initial release | DEFERRED | Owner chose Linux first. |
| Puzzle runtime design | DEFERRED | Separate owner decision required; existing boundary does not authorize runtime implementation. |

## Baseline and completed verification

The combined development pair from `43e5d6f` is immutable and was used for
the final exact A/B/C recovery, direct-link and rich fragment proofs.
Host SHA-256 `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`;
native SHA-256 `ff99e527cb4e0bb97eb914626d34148960b67b82cea1b96cab048740099b066a`.
The prior full official non-fixture suite completed **44/73 PASS, 29 FAIL**;
the original failing evidence is retained under
`/tmp/native-migration-official-broad` (three independently pinned shards).
Five corrected cases then passed in a separate targeted run:
dossiers-inventory, rich-structure, npc-reference, search, npc-identity-links.
Historical initial audit baseline (pre-PR transport correction): root verification: 310 all-feature tests (69 CLI journeys, 215 core, 21 media, 3 CLI, 2 diagnostics), formatting and strict Clippy PASS. Fresh native default and all-feature runs each passed 449 tests plus one existing ignored opt-in, nested formatting and strict all-feature Clippy PASS. The receipt audit of all 73 historical official cases found 217 recovery request/ack pairs, 98 full receipts, 119 redacted receipts, 76 retained files and zero audit failures; redacted receipts are explicitly not full digest evidence.

The remaining 24 failing cases were rerun against the same pinned pair
using reviewed verifier corrections where available. A failure is not erased
by changing a verifier: the original failure, reason, changed assertion and
superseding exact evidence must remain traceable.

## Independent focused acceptance added by this audit

- Current saved note-image spotlight: [actual X11 evidence](audit-projector.md) report SHA-256 `7ca7f03666c6e3500b344a7ad1f5584cb2e3c66acb3a8f86d27b8e154b1c6e6c`; Pause/Next, Resume, confirmed Clear, stopped restart and exact authoring/held pixels.
- Private mention/link/backlink actual X11 proof: [projector audit](audit-projector.md), exact pinned development pair.
- Typed contract consumer `e3dabcb`: 351 actual successful responses against all 141 advertised schemas; all local references and strict negative/receipt assertions preserved.
- Current neutral fictional atlas proof: [atlas audit](audit-atlas.md), 80 successful paired receipts, five grid transitions with actual distinct pixels for Square and both Hex orientations, hidden and None artwork equality, exact artwork-pixel ruler, linked pin, one confirmed fog edit and preserved held player PNG.
- [Regression case dispositions](native-regression-dispositions.md) preserve the original 73-case result and individually tracked reruns.

## Distinct outstanding decisions and release gates

Puzzle runtime design remains separately deferred. Do not infer permission for
arbitrary plugins or a campaign DB integration. Release gates include physical
Linux projector/monitor testing on the actual presentation host, representative
owner package compatibility using backed-up copies only, broader current optimized
regression and physical release artifact qualification, third-party notices/redistribution, and
installer/file association/update policy. Windows/macOS are later platforms.
No push or PR until owner readiness.


### Subsequent verified slices

- Corrected baseline targeted official run: 20/24 PASS; exact separate viewport/elapsed/note-image reruns raised cumulative baseline case acceptance to 72/73. The artwork native picker was subsequently verified on the final fixed pair using the combined real GTK Browse + seven-slot official replacement; separate baseline typed-path proof is not a picker PASS. See [dispositions](native-regression-dispositions.md).
- Independent integrated reviewed rich Cut (`7ccb133`), exact real GTK dual MIME, local Undo/Redo, one Apply/Save and held pixels: [proof](native-rich-cut-proof.md).
- Item stable-scope fix combined candidate: exact host `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`, native `b05a60efc474fa0fbc9f699f0995564b0f1a2c09a1ad646cc02356068c74a5b1`; default and all-feature native each 453 PASS + one ignored, strict Clippy/fmt/default locked build PASS. Independently verified actual abrupt-exit A/B/C report `/tmp/native-audit-fixed-abc/report.json` SHA-256 `4a417f1b196c612e479527e0463c29f356ec4682038066460a8a0be165abc0f2`: A unchanged, B-only detached save with fresh identity, C private qualified recheckpoint, both fresh stopped/Live null. Bounded detached recovery, not full in-place local rehydration.

- Item-side Connected Sessions (`f28514d`): independent actual exact same-name Item/active/archived Session, clean/dirty guards and stable cache incarnation, four exact workspace actions, no authoring/save, all 59 acknowledgements, matching held pixels and fresh raw. [Proof](native-item-connected-sessions-proof.md).

The fresh complete fixed-pair 73-case run finished **61 PASS / 12 FAIL**; all 12 original failures in that run then independently passed strict targeted reruns on the exact same pair, with source unchanged. Full original and targeted evidence/dispositions: [GUI case ledger](native-regression-dispositions.md). Whole-run result is not retroactively changed to 73/73; individual exact coverage is 73/73.

Final verifier-only commits `85a89a2`, `6fab819`, `781b504` retain historical assertions and add explicit readiness, private environments, actual held-phase samples and robust evidence paths. The last official portability checks passed for worker, map-authoring and map-display. No further GUI product source changes after `f28514d` are present in the exact tested 453-test native build.

### Consolidation verification

The current consolidation branch verified root 269 default / 311 all-feature tests, native 455 in each configuration (two opt-in ignored), formatting and strict Clippy both configurations. Fresh actual output consumer validated 352 successful CLI replies against all 141 advertised schemas (host SHA-256 `710706472b516d67b3ca370c99bb4652508879bd391ce58fe496201aa10f9f99`, verifier `1fef7cfd93dcd040426605b3ae45f928c854802bc645d2cc57a3d934fe84487c`, `/tmp/consolidation-schema-consumer.log`). Observed reply count is per-run evidence, not the method-catalog invariant; a separate independent rerun observed 353 successful replies. The production source for the native state extraction was byte-identical, and a focused no-proxy X11 sibling journey passed after a read-only accessibility admission correction. See [cutover readiness](native-cutover-readiness.md) and [current checklist](rust-migration-checklist.md); earlier full-suite counts remain historical and no new combined 73-case pass is claimed.

A clean current optimized Linux stage from immutable `65b4c5e` passed the
packaged CLI/GUI and traced sibling startup plus four focused actual private
X11 journeys (lifecycle, automatic crash recovery, temporary spotlight and
142,763,823-byte aggregate Open/Inspect). Exact artifact and report hashes,
independent review and remaining gates are in the [consolidation audit](native-consolidation-audit.md).

## Parity branch focused update

The current parity branch narrows A4 with [typed Item recovery](native-item-recovery-proof.md),
B2 with [exact child Location creation](native-location-child-proof.md) and
[bounded GM map thumbnails](native-compact-loading-proof.md#narrow-private-map-thumbnail-reads),
and B9 with [exact width-only image and column controls](native-note-width-proof.md).
These actual focused synthetic passes join the previously verified continuous root/column runs,
accepted Session beat read surfaces, private navigation and auto Presenter-mode changes.
Root verification: 280 default / 322 all-feature, 70 public CLI journeys, 375 successful
results against all 142 schemas, strict Clippy both configurations; integrated native
502 in each configuration plus two ignored opt-in tests and strict Clippy both.
The full current regression and clean optimized release qualification are not inferred from
these focused proofs. No whole previously partial/failed requirement group is promoted.

Remaining functionality includes arbitrary nested/cross-column rich editing and integrated
clipboard/IME/history, the unqualified specialized Item schema/artwork and other editor
recovery, broader record hierarchy/chart/catalog/session authorship, complete fictional
atlas and workspace workflows, and keyboard/accessibility/physical scaling.
Physical hardware, verified owner backup copies, distribution/notices and deferred
platform acceptance remain separate; puzzle runtime remains a separate decision.

## Later bounded parity-branch evidence

The current product has exact focused proof for loss-aware
[rich-range Copy/Cut HTML](native-rich-range-html-proof.md), [workspace
checkpoint feedback and held local editing](native-workspace-heartbeat-guard-proof.md#feedback-for-a-stale-workspace-action),
and [map lifecycle with historical links](native-map-record-lifecycle-proof.md).
The exact newer native product passed 633 all-feature tests (two intentional
ignores), strict Clippy/format and default-off build, and the headless
workspace passed 332 all-feature tests and strict Clippy/format. A fresh
actual CLI schema consumer validated 397 successful results from the
optimized host against all 142 advertised schemas. The newly registered
map lifecycle selected case passed on that newer product; the registry
contains 126 cases and no complete current aggregate pass is claimed.

The first clean optimized stage on product 53ee99d stopped at the
documented 1.5 GiB disk reserve during host compilation, before a new
stage was published. The earlier frozen optimized stage remains the latest
completed stage. Generated historical binaries were archived losslessly
with exact decoded hashes and no owner campaign data removed; a later
clean stage is necessary. External physical, owner-copy, redistribution,
other-platform and puzzle runtime gates remain distinct. No whole partial
requirement group is promoted from these bounded proofs.
