# Native Rust migration — cutover readiness

**Cutover remains gated: do not retire the legacy app or treat the native candidate as a qualified public release.** PR #1 contains the Rust native migration and large aggregate transport correction; the separate `rust/native-consolidation` branch improves architecture, documentation and verification without merging. The local `rust/native-parity` follow-up extends parity and performance; it is not merged or released. Original campaigns and the React/Tauri behavioral reference are preserved. The most recent clean optimized engineering candidate is [7d31314](native-7d31314-optimized-stage-proof.md), with packaged synthetic startup, exact sibling trace, 397 successful schema-consumer results across all 142 contracts and an exact synthetic compact-loading benchmark. The [full frozen 133-case registry](native-22671de-final-aggregate-audit.md) completed nonpassing (126 passed, seven failed); all seven separately corrected targeted retests passed, but a clean current aggregate remains a separate gate; the preceding [81298de stage proof](native-81298de-optimized-stage-proof.md) has 29 focused passing cases on its historical exact pair.

The [requirements-by-requirements status report](native-parity-requirements-status.md) distinguishes bounded verified behavior, remaining functionality/qualification, owner decisions, and external release gates. The subsequent [eight Rune identity corrections](native-0969955-identity-focused-audit.md) passed focused deterministic and separately corrected rendered workflows; the subsequent clean optimized stage passed. The [new complete exact 133-case registry](native-7d31314-final-aggregate-audit.md) recorded 129 direct passes, four original failures, and four separately passing exact-pair corrected retests. All seven prior frozen failures now pass directly; the new strict aggregate remains nonpassing.

The exact local Linux engineering candidate is packaged at `dist/native-rust-linux-x86_64-7d31314/ttrpg-gm-native-linux-x86_64-engineering-7d31314.tar.zst` (git-ignored, local only). SHA-256 `a3e372e2bc3fd1e925b8f43560d0a1a4b96b0bda203ab106e7ed6441de6fc166`. Its six regular staged files and original modes/bytes were independently rechecked after compression; it contains no campaign data or nonshipping binaries. Follow the sibling `LOCAL-ACCEPTANCE.md` and do not distribute or use originals for acceptance. Artifact provenance remains 7d31314: later commits are verifier/docs only.

## What is verified now

The [independent requirements audit](native-requirements-audit.md) traces approved requirements and current gaps. The [73-case regression dispositions](native-regression-dispositions.md) preserve the actual original run and targeted reruns; do not infer complete parity from the focused evidence.

The native replacement has a standalone Rust/Turso core, portable `.campaign` package, typed JSON-RPC and general CLI, default-off development diagnostics, shared bounded image preparation, and pinned Rune GUI. Archive-first record lifecycle preserves historical identities; permanent deletion is explicit and confirmed. Native dossiers and linked records, sessions/notes/visits, exact Location and atlas preparation/navigation, party inventory and typed Item fields, private/public separation, private rich-note preservation and bounded editor operations, named GM layouts/tabs/docking/history/position persistence, and independent Presenter/player Live/Next/Pause/Resume/Stop/checkpoint behavior have extensive exact synthetic CLI and actual private Linux X11 evidence. The detailed [requirements-to-tests checklist](rust-migration-checklist.md) is the source of truth for scope, not this summary.

- Current consolidation verification: root **269 default / 311 all-feature** tests (69 public CLI journeys), formatting and strict Clippy in both configurations; native **455** tests in each configuration (two opt-in ignored), formatting, strict Clippy in both configurations and locked build. The large aggregate transport correction separately passed actual real-host and X11 Open/Apply/Save, and the current focused no-proxy sibling GUI journey passed held pixels, saved-only Next, Resume and exact fresh readback. The earlier 449-test/310-root snapshot belongs to the historical audit baseline. This is historical consolidation evidence. The earlier committed product `30a5f0f` has 537 native tests in both configurations (two ignored), formatting, strict Clippy both, locked build and focused actual evidence. The unchanged headless product passed a clean 285 default / 327 all-feature root tests (70 CLI journeys), strict Clippy both and a fresh 397 successful results against all 142 schemas. The later frozen 95a53b9 run and optimized stage are recorded below; current-branch full acceptance and latest optimized qualification remain separate gates.
- Historical broad debug snapshot after first-Save correction: **53/63 PASS, 10 FAIL** (all preserved), [report and diagnosis](native-broad-debug-regression-689dc52.md). Later exact source and verifier follow-ups are additive evidence, not a rewritten broad result.
- Historical pre-owner-decision targeted debug snapshot: **23/25 PASS**, including all nine new registered workflow cases and full corrected note-image and Location preparation runs; two strict scroll workflow failures retained. Their final narrower same-state/physical Edit follow-up was **0/2**, leaving the historical scroll/remount/UI admission gates unresolved. The current v30 nonfocused-directory strict rerun now passes (see [proof](native-nonfocused-directory-positions-proof.md)); the focused-record strict rerun also passes (see [proof](native-record-editor-view-positions-proof.md)). The historical Faction verifier conversion failed before mutation at an unavailable empty-field accessibility Text interface. The v30 follow-up resolved that observation and a false aggregate-generation status warning ([proof](native-faction-current-v30-proof.md)); the complete current Faction normal/fresh-player/adverse verifier now passes. Prior passing actual membership and scroll workflows remain separately documented. Do not claim the entire native regression suite passes.
- Historical optimized Linux local candidate (general host plus native GUI, featureless locked/offline x86_64): both checksum manifests, packaged CLI, real sibling startup with development fixture ignored, no-proxy normal actual GUI persistence, player held/Next/Resume/Stop and **combined first Save** all passed under private virtual X11. See [historical optimized proof](native-current-optimized-linux-candidate-proof.md). Local candidate directory: `/tmp/final-linux-candidate-43cf2fc/manager` (not a redistribution artifact).

## Expanded local verification milestone

The 95a53b9 frozen debug regression evidence now includes all 99 non-fixture
results (89 passed, 10 failed) and a failed fixture timeout, with the other
fixture unobserved. Both fixture cases subsequently passed isolated retests
on their separate exact fixture pair. All ten non-fixture failures have now passed
separate exact-pair corrected reruns; original failures remain visible in the
[regression dispositions](native-regression-dispositions.md). This is not a
complete current-branch pass. The local Location-directory headless slice
passed 285 default / 327 all-feature tests, strict Clippy both, and 398 actual
successful CLI results across 142 schemas. The integrated native directory and
nested note product passed 507 default/all-feature tests (two ignored), strict
Clippy both, and [actual public directory](native-public-directory-links-proof.md)
and [nested-column](native-nested-column-insertion-proof.md) journeys.

A clean, locked, offline optimized Linux engineering stage has now been built
from the immutable 95a53b9 revision, using the default-off diagnostics policy.
The stage verifier passed checksum/manifest and exact packaged CLI synthetic
save/reopen, actual isolated X11 GUI writer lock, exact sibling host trace,
and ignored development-fixture startup. Staged host/native hashes:
`d324d1e92ebbe2a3c5280e17c94670ad708585eba100c60457dc64c969354526` /
`839ffd9555b52831a0bf6fc351ac2fadc62f174738693d5d2f9741e67c7d0757`.
Artifact directory `/tmp/native-parity-release/manager` is local staging only.
The no-proxy optimized lifecycle also passed held pixels, saved-only Next,
resumed player and exact fresh CLI/GUI readback. Separate optimized automatic
crash recovery, temporary note-image spotlight, large aggregate transport,
typed Item recovery, note widths, child Location, private artwork, Item
catalog aggregate, benchmark and synthetic copy-only qualification also passed.
The original qualification chain exited 1 on an older thumbnail verifier's
read-only remount race; the exact staged pair passed the corrected isolated
rerun. See the [expanded optimized stage proof](native-parity-optimized-stage-proof.md)
for exact evidence and timing scope. This artifact predates the latest parity
changes. No distribution, physical hardware, owner-package, or current-HEAD
release acceptance is asserted.

A prior clean optimized product stage was built from `5a7f37e` (the
subsequent `4ae4bae` commit changes only verifiers and documentation). Its
packaged CLI synthetic Save/Close/reopen passed. Current exact stage/build
and inventory hashes are in the [latest local notice review](linux-parity-candidate-notice-review.md).
The nine compatible focused optimized checks passed; an initially invoked
development-only nested verifier was rejected (as intended) by the release
binary and a separate actual X11 nested journey passed on that same stage.
See the [latest optimized stage proof](native-latest-optimized-stage-proof.md).
The separate frozen 103-case registry is complete: 89 initial passes and 14 failures. All thirteen initial non-fixture failures have separate corrected passing retests, and the workspace fixture passed originally. The lifecycle fixture failed its resumed public-description assertion initially, then passed a separate exact-pair full retest with the original assertions and a longer single-Resume observation window. See the [immutable aggregate and targeted dispositions](native-regression-dispositions.md#separately-frozen-4ae4bae-registry--completed-original-run-targeted-dispositions). This does not convert the frozen aggregate into a passing run.

The newer clean optimized `01d8fb2` local stage passed all twelve focused
qualification cases (aggregate exit 0), including actual recognized nested
columns, same-column private range operations, and keyboard split focus
retention. [Exact stage proof and benchmark](native-focus-optimized-stage-proof.md).
The planned intermediate 105-case registry was superseded before any GUI action
by the newer product `30a5f0f`, which adds exact local Session beat-title
recovery and bounded canonical H2 continuous editing. Both have focused
actual proofs ([beat title](native-session-beat-title-recovery-proof.md),
[H2](native-h2-continuous-proof.md)). A clean optimized stage for that exact newer source has now built and passed
all fourteen focused checks in its third independent qualification run
(aggregate exit 0). The two prior 13/14 aggregates remain immutable and
nonpassing; their separate corrected thumbnail and lifecycle retests are
also recorded. The fresh packaged CLI schema consumer passed 397 successful
responses against all 142 advertised schemas. See [exact latest stage qualification](native-release-candidate-stage-proof.md).
The latest 107-case registry ran separately with a dedicated development-fixture pair: 107/107 observed, 101 initial passes and six failures, both fixtures originally passed. All six failures have separate corrected exact-pair passing retests. The [original complete aggregate](native-regression-dispositions.md#separately-frozen-fa861d5-latest-registry--completed-original-run-targeted-dispositions) remains immutable and nonpassing; no all-passing full registry is asserted.
The separately frozen 110-case `21b9b7f` original registry is complete:
103 passes, seven failures, including both development fixtures. The
[immutable aggregate and dispositions](native-regression-dispositions.md#separately-frozen-21b9b7f-110-case-registry--targeted-dispositions)
distinguish independently passing exact-pair retests, the less strict
visible-dossier retest, and unresolved fixture/artwork verification. A
newer exact `7387368` optimized stage has built and passed all 20 focused
cases ([exact stage proof](native-7387368-optimized-stage-proof.md)). Its
separately frozen 113-case registry is complete, with 104 initial passes and
nine original failures (including the open workspace development fixture).
See [immutable aggregate and targeted dispositions](native-regression-dispositions.md#separately-frozen-7387368-113-case-registry--in-progress-targeted-dispositions).
The later private
[Session note leaf recovery](native-session-note-leaf-recovery-proof.md) has
its own exact proof; it is not included in that stage. The newer frozen
[81298de optimized stage](native-81298de-optimized-stage-proof.md) passed all
29 focused cases and checked 400 successful actual CLI responses against
all 142 schemas, including the exact directory-tree-health and tab-position
journeys. This is not a current-product or distribution qualification.
Full current-registry, owner copy, physical and distribution gates remain;
there is no release clearance.

The later `a568047` combined source includes the immutable
[image URL sharing](native-shared-image-url-proof.md),
[private Session place-note recovery](native-session-places-note-recovery-proof.md),
[loss-aware explicit rich-range HTML Copy/Cut](native-rich-range-html-proof.md),
[canonical faction hierarchy outline](native-faction-hierarchy-outline-proof.md),
and [local layout-name checkpoint fix](native-workspace-heartbeat-guard-proof.md#local-layout-name-input-during-the-exact-checkpoint).
The individually tested final toolbar slice passed 635 native tests
(two ignores), 332 headless tests, both format/strict Clippy checks, a
locked default-off native build, and the real held-heartbeat journey.
The faction outline passed its own exact-pair registered run. Both
combined-source format checks pass. These are not a full combined
candidate verification; the [new clean optimized stage](native-a568047-optimized-stage-proof.md) passed packaged synthetic startup/sibling checks and 398 CLI results across all 142 advertised schemas. The subsequent exact combined-source locked checks passed 639 native (two ignored) and 332 headless tests, both format/strict Clippy checks, and a separate development-only fixture build. Broader actual acceptance is still in progress.


The newer independent product milestones include [sticky Stop with unrelated map image preparation](native-image-jobs-proof.md#sticky-stop-and-the-exact-unrelated-map-image-owner), [literal recovery across all four Session note sections](native-session-note-leaf-recovery-proof.md#typed-recovery-for-all-four-session-note-sections), [release-only pointer split resize](native-split-pointer-release-proof.md), [explicit saved public map title and clear](native-map-public-title-proof.md), [complete actual narrow and wide sidebar directory journey](native-sidebar-directory-proof.md#complete-v7-actual-journey), and [typed Session metadata recovery](native-session-metadata-recovery-proof.md). The latter exact product at `1af2910` passed 673 native tests (two ignored), 332 headless tests (70 CLI journeys), both strict format/Clippy checks and a locked default-off build, plus an independent actual two-branch detached recovery journey. Original frozen 119-case aggregate (109 pass, ten fail) is still historical/nonpassing; targeted corrections do not rewrite its results. The frozen 22671de registry has 105 ordinary release, 26 debug-replay and two development-fixture cases. The separate, actual optimized [search conversion](native-search-proof.md#exact-22671de-optimized-actual-search-retest) changes the current registry to 106 ordinary release, 25 debug-replay and two development-fixture cases; the original frozen run remains distinct. The optimized stage passed. The separate [complete frozen registry audit](native-22671de-final-aggregate-audit.md) records all 133 reports (126 pass, seven fail) and seven separately passing corrected retests; it does not qualify subsequent product changes or replace the original nonpassing aggregate.

## Owner decisions and implementation gates

The owner has confirmed Linux first, Apache-2.0 application license,
archive-first with explicit permanent deletion, canonical faction memberships
and explicit safe per-link visibility, separate private-by-default Item/Thread
public cards, and the ephemeral GM-operated puzzle boundary. The
[decision register](product-readiness/decisions.md) also records approval of
bounded automatic recovery with session-only Undo/Redo, private persisted
faction banners, GM-only NPC focal positions, one guarded explicit draft,
private exact-record mentions and computed backlinks, and a confirmed
temporary note-image spotlight. Current implementation evidence:
- [Automatic recovery](native-auto-recovery-proof.md): bounded app-owned accepted-working-state snapshots, explicit detached restore and session-only Undo/Redo; bounded [unapplied local editor buffer recovery](native-unapplied-recovery-proof.md) now preserves private review fields separately from accepted authoring; [NPC](native-npc-text-recovery-proof.md), [dossier](native-dossier-recovery-proof.md) and [typed Item](native-item-recovery-proof.md) detached local rehydration have focused proof; complete specialized editor workflow serialization, in-place draft rehydration, aggregate limits and power-loss durability remain open.
- [Private artwork](native-private-artwork-v28-proof.md): private persisted faction banner and GM-only NPC focal metadata verified, with held player pixels unchanged.
- [Private rich-note mentions](native-private-mentions-v29-proof.md): exact typed mentions, inline private click and computed private backlinks verified; bounded rich editing and broader beat-detail parity remain open. [Exact image and two-column widths](native-note-width-proof.md) have actual raster, storage and held-pixel proof; arbitrary nested and cross-column editing remains partial. The [native rich fragment proof](native-rich-fragment-proof.md) verifies exact same- or multi-paragraph canonical range copy/paste with normal and false mark preservation, explicit review, Undo/Redo and held player isolation. The [mixed continuous editor](native-mixed-body-continuous-proof.md) now admits a bounded canonical paragraph/quote body run in a recognized container, preserving real block style, private marks, local history and exact owner scope; arbitrary heading/body, other block kinds and cross-column editing remain partial.
- [Temporary note-image spotlight](native-note-spotlight-v30-proof.md): preview/confirm, frozen independent cue, held Pause/Next, Clear and restore verified without permanent Scene.
- [Guarded draft navigation](native-draft-navigation-proof.md): ordinary tab/roster/history/mode and lifecycle confirmation implemented, with exact serial Apply/Save; [specialized and direct-link transitions](native-specialized-draft-navigation-proof.md) extend the same explicit gate. Reviewed non-destructive specialized Apply/Confirm can precede a separately acknowledged Save; ambiguous publication/removal/map-placement actions retain their dedicated guards.
The earlier consolidation clean optimized Linux candidate passed exact packaged startup, no-proxy lifecycle, automatic crash recovery, temporary spotlight, and large aggregate transport under private X11; see the [consolidation audit](native-consolidation-audit.md). Full optimized regression, physical and distribution acceptance remain gated.

Puzzle runtime/control design remains unapproved beyond the existing
GM-operated isolation boundary; the
[feasibility research](puzzle-runtime-feasibility.md) does not authorize
runtime selection or arbitrary plugin execution.

Other remaining bounded parity limitations include complete direct continuous/nested rich editing, broader HTML/RTF clipboard interoperation beyond the focused explicit rich-range HTML Copy/Cut export, complete set of literal fictional stat fields beyond the [bounded descriptive Traits editor](native-npc-private-traits-proof.md), specialized workspace/camera/catalog coordination, full per-pane editing, and additional directory/card/window fidelity. Proposed crafting, external bestiary/providers/import, inventory automation, additional rules/fields, and companion/network features are not silently promoted into requirements. Consult checklist rows for exact implemented, partial, proposed and deferred status.

## Linux accessibility correction

The [Linux directory AT-SPI diagnostic and exact correction proof](native-directory-a11y-diagnostic.md) reproduced settled dangling newly visible child references and then verified the narrow pinned dependency fix on the same object refs and full tab-position journey without fallback. Other upstream focus/geometry cases and physical screen-reader qualification remain distinct gates; this is not universal accessibility or release acceptance.

## External qualification remaining

1. **Representative Linux physical hardware:** real independent player output on actual second monitor/projector, fullscreen/monitor targeting, mixed DPI, unplug/reconnect/placement loss, representative Wayland and supported desktop, keyboard/IME and dialogs. Virtual X11 software Vulkan is evidence, not physical hardware acceptance. Linux first; Windows/macOS later.
2. **Representative original package compatibility:** owner-provided copies only after verified backup; exercise open/read/save-copy/moved-copy/fresh reopen, confirm record identities, managed assets, workspace and checkpoints, with no loss. Existing synthetic v1–v30 and old-reader tests are not a substitute for the owner's data. Never test the only original.
3. **Distribution/notices:** [historical compiled input and embedded-asset notice review](linux-current-candidate-notice-review.md) exists. The refreshed current compiled inputs are recorded in the [consolidation audit](native-consolidation-audit.md), but four upstream root/wrapper notice gaps, MPL exact source availability and complete linked/embedded/system runtime attribution, terms and distribution review remain. No external distribution/NOTICE/legal clearance. Application Apache-2.0 does not waive third-party obligations.
4. Installer/default association/MIME and signing/update policy, final current physical acceptance and explicitly approved requirement deferrals remain release gates. The owner has not authorized removal of the reference app, push, PR, or public distribution.

Until these are resolved, the native candidate can be evaluated locally on synthetic packages; do not declare full functionality parity or retire the legacy reference. The frozen feature branch and all evidence remain available for review and the eventual PR.
