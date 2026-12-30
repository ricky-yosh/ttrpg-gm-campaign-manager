# Integration log

[Blood 0.0.26](blood26.md) · [Private views](frames26.md) · [Debian integration](joined26.md) · [Acceptance gaps](scope26.md) · [Offscreen comparisons](windows26.md)

[Blood 0.0.25](blood25.md) · [Debian and Ubuntu](joined25.md) · [Earlier replay](qualification25.md) · [Private UI comparisons](sea-glass25.md) · [Live CLI and GM](observation25.md) · [Mounted reconnect](reconnect25.md)

[Recovered dev workspaces and Linux runs](dev-linux.md) · [Combined checks](dev-linux.md#combined-run) · [Private editors and generated walks](dev-interactions.md)

[Queue](queue.md) · [Requirements](../docs/architecture/matrix.md) · [Evidence rules](../docs/architecture/verification.md#what-counts)

**Historical runs.** Each result applies to its recorded revision and target.
The command blocks include retired drivers. Process-test links point to
their current equivalents. For new runs, use the [native trial index](../tests/native/README.md)
and [build instructions](../docs/builds.md#reproduce-the-checks).
See the [Linux and Mac comparisons](native-tests.md) for the driver port.
Earlier Mac results do not qualify the replacement drivers.

## Blood 0.0.28 port

**Mac development and release builds passed.** On macOS 27.3.1 arm64, build
90890170 used the working copy over `7cb0b523`, source SHA-256
`ccc7c197a2085d37937bab5d6cd0ab9c0b0c3c7d5db8444176cf1c0031301dc1`.
Release manifest SHA-256
`7327293956bc18f346dd30bfabbdcc7a50cfd412696b377f787516f297c99a31`.
The [pinned compiler](../docs/builds.md#development-checkout) was
`43475fb3`, store `b6a0044a`, with packages from `c3b7430d145e`.

- `scripts/check-blood.sh` passed both starter profiles. Application, planner,
  driver and probe locks verified offline. The migration scan flagged four
  wheel-input test sites and proposed no rewrites.
- Uncached `BLOOD_JOBS=3 scripts/test.sh` passed 2 planner, 1,043 application
  and 11 driver tests. Lint reported 17 advisory findings.
- `scripts/verify-models.sh` passed 8/8. The generated driver built and
  passed 6/6 walk tests. These checks do not qualify full process replay.
- `scripts/build.sh dev` and `scripts/build.sh release` passed. The Mac bundle
  passed strict deep signature verification. `scripts/test.sh --smoke` passed
  13/13 with synthetic fixtures. Local runs under `build/evidence/native/`
  were `run-hX9qLRST`, `run-W5t5jTqq`, `run-GDFhUPK7`, `run-tx6p0GLQ`
  and `run-EgIbfdLu`.

The Linux release archives matched their published hashes. Linux execution,
[Q50](queue.md#q50), full integration and visible Mac behavior including
wheel scrolling remain unqualified on this build.

## Blood 0.0.27 port

**Local Mac builds and 13 smoke cases passed.** On macOS 27.3.1 arm64,
build 61579401 used the working copy over `e7df6a0f`, source SHA-256
`b7dbdee48e125c431b25503469da9fbe38ea40255763a92bc7ae68c211e83be9`.
The release manifest SHA-256 was
`1a264499c16b7ffe189b3f1114ae0e02eace5596d7a9f3a04ba32a19b9fb3aa9`.
The [locked setup](../docs/builds.md#development-checkout) used compiler
`fcb6d629`, store `b6a0044a`, and packages from `635fdfc3b31d`.

- `scripts/check-blood.sh` passed both starter profiles. The application,
  test and planner locks verified offline. All three isolated probe locks
  passed `scripts/trial-probe.sh --check-locks`.
- Uncached `BLOOD_JOBS=2 scripts/test.sh` passed 2 planner, 1,043 application
  and 11 driver tests. Lint reported 17 advisory findings.
- `scripts/verify-models.sh` passed 8/8 and the generated driver built
  with 6/6 walk tests. This does not qualify full process replay.
- `BLOOD_JOBS=2 scripts/build.sh release` and the corresponding dev build
  passed. The bundle passed strict deep signature verification.
  `scripts/test.sh --smoke` used disposable fixtures. Local evidence under
  `build/evidence/native/` includes `run-OPMMxQt8`, `run-TWi8YgU6`,
  `run-jP7NUFzn`, `run-L0Pg5ztV` and `run-KegbowrX`.

Linux archives were checked against published hashes only. Linux execution,
[Q50](queue.md#q50), full integration and visible Mac qualification remain open.

## Sea Glass and private NPC statblocks

[Controls, encounters and measured results](dossier26.md) track Q05, Q58 and the expanded J1-G.4 check from `732db88` through `1b93c47`. [Side-by-side comparisons](controls26.md) cover the Linux renderer. Native Mac visual review remains open.

## Native Blood dependency migration

**Mac builds passed. Qualification remains open.** On macOS 27.3.1
(26C91) arm64, revision `336935ca8209288ccdba890831eb2b3fe3a175a6`
produced dev and ad hoc release build 58407913 with Blood 0.0.26
(`26b18274`, store `33f2e756`). Release manifest SHA-256
`3cd58192f4297919bf4fc2e1e0bb505f7c16a8da1a6a2052c739686523f1a833`.
Use the [locked setup](../docs/builds.md#development-checkout) and
[qualification commands](../docs/builds.md#reproduce-the-checks).
All fixtures were synthetic.

- A fresh package cache reproduced the application lock offline. The
  application, verifier, storage, player and Gate R graphs resolved 13, 1,
  1, 10 and 11 packages respectively. The driver and planner resolved zero.
- During implementation two consecutive `scripts/test.sh pkg/contract`
  runs executed three then reused three passes. In a disposable copy,
  tightening the decimal length limit from 20 to 19 reran and failed the
  affected test while reusing the other two. With the source restored,
  `BLOOD_NO_VERDICT_CACHE=1` executed all three successfully.
- The uncached application run passed 998/1000. Both failures matched the
  original vendored control at `0f53408b` including measured values in
  `window_tests.blood:396` and `layout_sheet_tests.blood:448`. The driver
  passed 11/11 separately, planner 2/2 and Presenter models 8/8.
- Strict signature verification, the Mac distribution comparison and
  13 smoke cases passed. Integration passed 266 cases including seven
  generated cases before `gm focus-save` hit EOF after `window.puzzle`
  (run `run-J35ko3ID`, `native/process.blood:126`). The prior vendored
  GM probe with shared owner and CLI binaries stopped at the same request.
  Separate player and Gate R runs passed three and two cases respectively.
  Remaining GM checks and the full comparison sequence are unverified.
- No Linux execution on this revision. The [previous Debian results](finish26.md)
  cover an earlier build only. Run the full Linux workflow on this branch
  before claiming cross-platform qualification.

## Blood 0.0.26 combined run

On 2026-12-29 UTC, Debian 13 build 56723926 at `a3545220` joined the
[private views](frames26.md) with the application below. Follow the
[headless results and earlier CLI failure](finish26.md), [offscreen GM
and receiver comparisons](gallery26.md) and [open checks](scope26.md).

## Private editors and Map

On 2026-12-29 UTC `b6d4667b` joined the [launcher and private host changes](arrival26.md),
[Map setup and inspectors](inspectors26.md) and [scoped checks](scope26.md).
These focused results distinguish owner, CLI, Linux Rune and manual checks.
`d830f6f2` remains the [earlier matched build](joined26.md).

## Mounted input and recovery

On Debian 13 the [combined retake](reconnect25.md#combined-run)
covers a lost snapshot and conflict actions beside Activity. Compare
the [nearby ruler](motion25.md#held-ruler) with the earlier held Move.
These offscreen results leave native and physical qualification open.

## Apple Silicon integration

**In progress, 2026-12-26 UTC.** Commit `0ba8d2d7` joins verified
`main` (`ffb2755a`) and the previous local `dev` (`1bb39f3a`).
The resulting tree matches `main`. [PR 29](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/29)
landed by squash, with the same tree as `133078ef`. Its source branch
was left untouched. The old local development tree was already present
at `82e2dc9`. No older pass transfers to a changed target.

The [queue](queue.md#requirements) still distinguishes 49 accepted,
10 proposed and two deferred requirements. Each of the 61 focused checks,
the full coverage walk, 110-file documentation scan and 20 coverage
tests passed on this baseline. The walk includes 125 cases, seven J3
steps and six gates. It confers no runtime credit.

### Resuming the dev checkpoint

**Work in progress, 2026-12-26 UTC.** The merged code at `c9cd6b1e`
(jj `uovwroqr`) includes the owner and CLI, native workspaces and tests.
It follows the frame handoff change `ea6bbb66` integrated at `8bba8f00`.
The [queue](queue.md#requirements) keeps its previous dispositions.
None of the 49 accepted requirements has fresh end-to-end qualification.
The 21 implemented, 22 pending and six manual rows describe the starting
point. Some pending rows now have code. Use synthetic fixtures only.

The [Mac baseline](#mac-baseline) toolchain applies. At the join,
`scripts/blood check pkg/desktop`, `(cd tests && ../scripts/blood check native)`,
coverage, Markdown links, the 20 coverage tests and whitespace checks
passed. These are source checks. Luna reviewed individual changes,
including the redo permission, proposal overlay, layout and frame handoff.
The combined revision still needs independent code, acceptance and UX review.

A subsequent unfiltered `scripts/blood check` caught two obsolete portrait
test calls and a capability diagnostic in the SDK guide. The portrait
fixture now passes its editor state and `scripts/blood check pkg/gmforms`
passed. The [test wrapper](../scripts/test.sh) excludes the SDK's own
guide. Its full integrated run is still pending.

| Work | Last evidence and next check |
| --- | --- |
| Q09, Q14, Q54–55 | Joined v2 admission and copy-only restore, scoped editing, PNG alpha, layers, painting and reversal. An intermediate owner run passed 151/152. Reimport failed with a direct fixture write. The updated case uses the multipart owner upload and needs a rerun. Recheck media retention, cross-editor cache pressure, CLI grants, retries, and the [watermill fixture](../docs/architecture/map-art-checks.md#watermill-fixture). |
| Q05, Q10, Q21, Q56–59 | Joined editor-specific state, Records and Map, Activity, linked previews, proposal review and receipts, reusable controls and private hosts. Recheck mounted control IDs, accessibility, focus, composition, detached return and draft recovery. Validate scoped previews and approval once across restart. Run the shared-token and local-override comparison with dirty input, paused Live and reviewed Next. |
| Q26, Q35, Q38, Q60–61 | Joined ordered delivery, intentional movement, ruler and fog, private portraits and explicit return. Check the last private inspection and Stage changes, dependency loss, Blank and cancellation against actual player pixels. [Live trials](../tests/native/README.md#live-trials) still need paired builds. A dev-only motion attempt stopped at lab attachment before gestures. |
| Q27–28, Q30–31, Q48 and other accepted rows | Generated process/replay qualification, shared puzzle input across hosts, launcher recovery, distribution exclusions and diagnostics need follow-through. Keep the existing [gates](../docs/architecture/gates.md) and all earlier pending rows open. |

**Failure evidence.** Matching dev and release builds of `ffb2755a` passed
on this Mac. The baseline `scripts/test.sh --integration` passed driver,
CLI, creators and future-WAL cases, then stopped in `J1-S.6-restore` at
`trial.Stream.line_by` in `native/process.blood:137`. Reproduce first with
the same deadlines. The original logs are local under
`/private/tmp/cgm26-runs/base`. They are disposable and excluded from Git.

**Frame evidence.** On the isolated Q26/Q38 change, a split control reply
delayed by 625 ms reproduced an observer timeout at 501 ms. With bounded
read-ahead the ACK arrived 284 ms before the reply. Build `66674233`
and driver `c4c0ad35c7b682aa` passed 28 fixed reveal cases and both render
sets, 3/3 each. The large case matched both 128-chunk RGB planes with ACK
capture at 342 and 372 ms. A separate 4,750 ms startup delay reproduced
EOF after lease expiry. It does not identify the original startup or Linux
failure. See local `/private/tmp/cgm26-runs/fog.md` and `fog/evidence`.
Neither timing control changed shipping deadlines.

**Next run.** Follow [development setup](../docs/builds.md#development-checkout)
with Blood 0.0.23. Run `scripts/test.sh`, `scripts/verify-models.sh`,
`BLOOD_JOBS=1 scripts/build.sh dev`, `BLOOD_JOBS=1 scripts/build.sh release`
and `scripts/test.sh --integration` in order. Run the opt-in
[visible trial](../tests/native/README.md#visible-private-editing)
separately on an awake Mac. The hidden two-window probe ran in development
only. The optimized probe refused the sleeping built-in panel. No running
visual comparison, VoiceOver, independent projector, physical puzzle
hardware, Linux or release qualification transfers to this checkpoint.

### Mac baseline

macOS 27.3.1 (26C91), arm64, Xcode SDK 27.3, Blood 0.0.23
(`d1b78d0b`, store `ce5d0f30`), pinned SDK `f3fc22cb`, Python 3.14.4.
Used the [project wrappers](../docs/builds.md#reproduce-the-checks)
with verified cached inputs and disposable synthetic data only.
Local logs live outside the product in `/private/tmp/cgm26-runs/base`.

| Check | Expected | Observed |
| --- | --- | --- |
| Offline app and driver locks, CI helper tests | No lock changes, test suite passes | Unchanged, 28 tests passed in `ci.log` |
| `scripts/test.sh` in the sandbox | All selected tests pass | 390/392 in `test.log`. The first desktop and launcher window mounts failed in `pkg/desktop/window_tests.blood` and `cmd/launcher/main_tests.blood`. The failing assertions do not isolate the cause. |
| `scripts/test.sh` with graphics access | Same sources and suite, with the Mac graphics host | 392/392 app and 8/8 driver tests passed in `native-test.log`. No visible UX credit. |
| `scripts/verify-models.sh` | All pinned model and paired schedule checks pass | 7/7 passed in `models.log`. No general schedule exploration. |

Only the built-in display was connected during initial discovery. Physical
extended-display checks need the [audience fixture](../docs/architecture/audience-route.md)
and an independent observer. No x86-64 Debian or Ubuntu runner was available
in this checkout. Repeat the [Linux runs](linux-native.md) and
[offscreen checks](rune-linux.md) on the integrated revision.
The original large-fog failure remains open. A later successful frame alone
cannot explain the earlier refusal.

### First local increments

The [baseline](#mac-baseline) toolchain and synthetic data rules apply.
All commands used `scripts/test.sh` with the native engine. Logs below
are relative to `/private/tmp/cgm26-runs`. The `base` directory also
holds `focus-index.log`, `coverage.log`, `links.log` and
`coverage-tests.log`. The individual reports are in `focus/Q*.md`.

| Revision and cases | Fixture and command arguments | Expected and observed |
| --- | --- | --- |
| `85c9d655` integrating `cf498532` and `60d7c1b4` · Q09, Q54, Q55, Q58 · J1-S.10, J1-M.14, J2-U.1 | Canonical P6 and PNG fixtures, one translucent red pixel over blue, malformed input and local Rune controls. `pkg/imageimport pkg/artwork pkg/engine/chunks_tests.blood pkg/gmmap/media_tests.blood pkg/gmstyle` | 39/39 passed. Unchanged P6, transparent pixels with zero hidden RGB, bounded chunks, linear compositing and scoped focus/selection. See `base/first-integration.log`. |
| `7a18a246` integrating `c2f9898c` · Q21 · J2-L.9 | Command-K, Return and Space on a synthetic desktop scene at 1180, 1380 and 1700 pt. `pkg/desktop/window_tests.blood` | The first helper skipped the redraw required for a newly mounted focus target. With actual key events the Notes and Plans arrangement still missed focus at 1380 pt, 11/12. Targeting the mounted panel passed 12/12. See `shell/activity.log`, `shell/activity3-unfixed.log` and `base/activity-integrated.log`. |
| `6b71f49d` integrating `580edc14` · Q59 · J2-U.2–6 | Synthetic nested layouts and placements. `pkg/gmlayout` | 8/8 passed, including invalid saved trees, return, stable placement and compact geometry. See `base/layout-integrated.log`. |

Luna reviewed these source increments independently. After review, the
unchecked sampler became private, controls gained selection and focus
semantics, the Activity route was corrected, and validation rejected an
active pane from another workspace. All merged paths matched their reviewed
sources. These focused checks do not establish a running app comparison,
a real scoped CLI round trip, VoiceOver, a projector result or a new
Linux pass. Recheck the affected cases with the complete owner, desktop
and driver. The [physical trials](../docs/architecture/display.md) remain open.

## Linux toolchain and race controls

**Local observations, 2026-12-26 UTC.** Debian 13 x86-64-v3, glibc 2.41,
Clang and LLD 19.1.7, OpenSSL 3.5.7 and Python 3.12.14.
The [missing pin](#audit-baseline-after-pr-28) was an unprepared checkout.
The [project bootstrap](../docs/research/blood-linux.md#observed-on-2026-12-26)
and `scripts/prepare.sh` succeeded from upstream and from verified archive
cache. No dependency changes. At `c372a696` and `a44048f9` both offline locks
remained empty and byte-identical. The five package trees matched the SDK,
including all 18 verification pins at that revision.

| Blood 0.0.23 input | SHA-256 |
| --- | --- |
| [Linux x86-64 release](../scripts/bootstrap-blood.sh) | `22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a` |
| Compiler `304e45c1`, store `ce5d0f30` | `94a976eface5c6d2aa6e47ecc67791e0efbd041c6cc01b56c430428855e3d654` |
| SDK `f3fc22cb` | `c60354962c04f70e8a442c07977edf244d5383e2d626469df023f9e4fc55b4f9` |

The run used one worker and disabled verdict caching. The runner and child
probes used the disposable examples from `c372a696`.

- [Runner](../docs/research/blood-verification.md#reproduce-the-release-checks)
  passed 299/299 in each of default, native and release, plus native pipe 1/1.
  The seed 0 pagination fault and exact replays exited 1 as expected.
  Original `525 < 535`, reduced `0 < 1` twice. The seed filter excluded only
  the unrelated greeting. The linked commands retain both tokens.
- [Child](../docs/research/blood-process.md) passed 1/1 native and 1/1 release.
  Each replayed `bt1_4_echo_0_2_1_2` twice. A runner tape parameter plus
  process effects was refused in both modes (exit 2), as documented.
  This runner constraint leaves [generated app replay](../docs/architecture/gates.md) separate.
- For the [schedule control](../docs/audit/concurrency.md) at `a44048f9`,
  we injected a duplicate B on `s.pending && a is .CliDependency` in disposable copies.
  Old focused tests at `c372a696` passed 3/3 despite the fault. The new
  forward event check failed as required (2/3 passed). On unmodified inputs
  `scripts/verify-models.sh --focused` passed 3/3 and the full script passed 7/7.
  This recovers independent event expectations for two pairs only.

The [full local runs](linux-native.md) cover the Linux application, both CLIs,
fixed Presenter cases and extracted packages. See the [large frame failure](render-observer.md)
and [linked libraries](linux-dependencies.md) before reusing these results.

Local logs are retained outside the checkout under `gm-blood23-evidence/log`
(`environment`, `lib`, `pins`, `races`). [Matching CI](../docs/architecture/verification.md#what-counts),
recorded histories and physical output remain open.

## Blood v0.0.23

Local upgrade from `fee80628` on 2026-12-26 UTC, macOS 27.3.1 arm64,
Xcode SDK 27.3, Apple Clang 21.0.0 and ld-27200. The [release](https://github.com/anomalyco/blood/releases/tag/v0.0.23)
and [SDK](https://github.com/anomalyco/blood/tree/f3fc22cb0beab5bef698feaf274a7d472deb61af)
were pinned together. The project wrapper reported `0.0.23 (#d1b78d0b, store vintage #ce5d0f30)`
and rejected the previous compiler. Fresh and repeated offline bootstrap
and preparation passed. Both workspace locks were unchanged.
`scripts/check-blood.sh` passed dev and release starter tests, execution,
check, lint and standalone compilation. The [runner](../docs/research/blood-verification.md#reproduce-the-release-checks)
and [child process](../docs/research/blood-process.md#reproduce-the-positive-control) probes used synthetic inputs only.
The Linux x86-64 and ARM64 release archives matched the published checksums.
Neither Linux compiler ran here. Older results below apply to their recorded builds.

The [local checks](../docs/builds.md#reproduce-the-checks) used disposable
fixtures, one build worker and disabled verdict caching. `scripts/build.sh dev`
and `scripts/build.sh release` built eight and six binaries. Local ad hoc Mac
build `98745495` has source SHA-256
`446b0fcbba61862b6052fcc23e12263b6fd769f25725ae4a11669a7eb06e4e37`.
The bundle passed strict signature and [distribution checks](../tests/native/distribution.blood).

- `scripts/test.sh` passed 390/390 native app and 6/6 driver tests with Metal
  available. The application had 14 lint advisories. The sandbox hid Metal
  on the first run. Clean last close also removed the WAL before the old
  [replacement fixture](../pkg/storage/admission_tests.blood) could inspect it.
  Snapshotting committed frames while the synthetic writer was open restored
  both main-file and WAL replacement checks.
- `scripts/verify-models.sh --focused` passed 3/3 and the full selection
  passed 7/7. The [two races](../tests/verification/schedules_tests.blood)
  checked both orders, enabled actors, failure identity, shrinking and replay.
  The released library no longer includes the general schedule explorers.
- `scripts/test.sh --integration` verified 180/180 cases across 24 native
  runs, including both render sizes, 34 recovery cases, restricted puzzle
  helpers and hidden GM and player windows. All nine [Mac comparisons](../scripts/ci/integration.py)
  passed, including ordered updates during composition and blanking on
  loss in both dev and release. Storage trials used APFS,
  [WAL, synchronous FULL and fullfsync](../pkg/storage/sql.blood) with SQLite
  3.54.0 as the independent reader. The extended commit crash simulation
  passed. In [J1.3](../tests/native/interruptions.blood), a 1 KiB
  cap initially interrupted admission. A detached writer produced a valid
  45,352-byte WAL with unchanged campaign state. The next append stopped
  at 46,376 bytes. The old state survived and an identical retry committed
  once. The Presenter and puzzle specification blobs were `d092c8a8` and
  `9a155e33`. Local evidence is indexed in
  `build/evidence/blood-0.0.23-98745495/native-reports.json`.
- `python3 -I scripts/ci/smoke.py "build/Campaign GM.app/Contents/MacOS"`
  passed launcher startup, save, reopen and permission denials in a
  temporary home. No physical display or power-loss qualification.

The link check passed. The coverage validator and two of its tests failed
both here and on the unchanged base. The design catalog omits 69 tracked
media files. A disposable copy containing just the 61 catalogued assets
passed the validator and all 13 tests. The original media and validator
were unchanged.

## Audit baseline after PR 28

At `11a7071` (Linux x86-64), the [hosted plan](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51871620798/job/160369941586)
stopped before either platform suite on the design inventory. Local links passed,
coverage rejected 267 unindexed paths and the two focus tests failed out of 13.
The earlier 69 count above describes the earlier working set. The [race audit](../docs/audit/concurrency.md)
compares `b6cb04b` and `11a7071` by source. The Mac totals above belong to the
reported build. At that time the audit checkout lacked its reports, the v0.0.23 compiler and SDK.
`scripts/blood --version` stopped at that missing pin. [Subsequent Linux setup](#linux-toolchain-and-race-controls) used the required release.
`python3 -I scripts/puzzles.py --check` and 28 Python checks under `scripts/ci`
passed on the baseline. Neither exercises the application.
The isolated audit follows the merged v0.0.23 pin. Do not reuse an older
worktree’s v0.0.19 wrapper, prepared SDK or verdicts.

## Approved player controls

**GM decision, 2026-12-26 UTC.** [Pause](../docs/architecture/presenter.md#serialized-transitions)
holds the last publication. Deliberate Blank hides it without ending the
session. Fresh review and explicit Publish are required to show content again.
[NPC portraits](../docs/architecture/npc-projection.md) start image-only.
A public name or alias requires separate opt-in and approval with the image.

This resolves `return-policy` and `name-default` for [Q26](queue.md#q26),
[Q60](queue.md#q60) and [Q61](queue.md#q61). [J3-V.4–6](../docs/architecture/live-checks.md#ordering-and-loss)
and [J3-D.10–11](../docs/architecture/display.md#live-map-checks) remain
pending. Existing still-scene tests cannot verify these additions.

## Pre-implementation UI audit

**2026-12-26 UTC, Linux x86-64.** [Application source](../docs/audit/README.md)
at `11a7071`. The [concurrency comparison](../docs/audit/concurrency.md),
[catalog](../docs/design/inventory.md), private layout, presentation and
map contracts through `fcd77c11` change documentation and its checks only.

- Compared all 328 input paths to their tracked bytes and the separate
  recovery copy. [Full decode](../docs/design/inventory.md#review-beyond-hashes)
  with Pillow 13.0.0 and FFmpeg/ffprobe 7.1.5 found 240 distinct readable
  files. [Disposition and provenance](../docs/design/sources.tsv) preserve
  all inputs, including the 88 aliases. No product archive was built.
- Python 3.12.14, Git 2.56.1. The [three documentation checks](../docs/builds.md#reproduce-the-checks)
  passed at `fcd77c11` with 61 requirements, 125 explicit cases, seven
  clue steps, six gates, 260 queue rows, 118 design IDs, 240 media files,
  105 Markdown files and 20 validator tests. This resolves the two local
  validator regressions recorded above. It says nothing about a new CI run.
- [Private workspace checks](../docs/architecture/workspace-checks.md),
  [authorized public movement and portrait tests](../docs/architecture/live-checks.md),
  [scoped map editing](../docs/architecture/map-access.md#scoped-map-checks) and
  [alpha tests](../docs/architecture/source-art.md#transparent-import-checks)
  are plans. No new app execution, physical projector, battery, VoiceOver or
  distribution result. Preserve earlier evidence only at its original scope.

## Native Blood puzzles

See the [migration record](native-puzzles.md) for the pre-port baseline, source pins,
helper and setup checks, GM workflow, Presenter observations and manual limits.
The older helper entries below describe the versions tested at the time.

## Hosted beta checks

[PR #20](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/pull/20)
landed on `main` at `4e2df4c`. The PR head `0c8ac9b`, Actions merge `e0c48e4`
and squash share tree `77d47a25fe939711bb9c0e7d249f6299dfbc8a02`.
[Ubuntu 24.04](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51254901245/job/158322846525)
passed 289/289 native tests and [macOS 15](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51254901245/job/158322847392)
passed 346/346. Both jobs built dev and release binaries and passed smoke
checks. These runs cover that tree only. Physical display safety remains open.

The earlier log records local work on `codex/dev` from `56e826a`, including
the fast-forward to `0f605be`. Its [worker branches](#local-branches) and
hashes predate the squash.

## Tested tools and targets

Historical baseline for the runs below, Blood v0.0.19, standard library vintage `c0ae8ad1`, package source
`2d107f137191b2c89b36998034017627a48fbf34`. The [bootstrap](../scripts/bootstrap-blood.sh)
checks platform archives. The former preparation script verified sources
and staged `bsqlite`, `verify`, `abi`, `image` and `ui` under ignored package paths.
The [launcher](../scripts/blood) checks the exact compiler identity.

Unless specified, local Mac results use Apple Silicon, macOS 27.3.1 (26C91), APFS and
Blood build `54f5e63e` with `BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1`.
They concern disposable synthetic fixtures. Recheck on Linux before claiming
either cross-platform gate. Avoid user campaigns and connected audience screens.

## Continuous build trials

These results predate the [native process driver](native-tests.md) and
numbered CI builds. They apply only to the revisions and commands recorded here.

At [`92346ea9`](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/commit/92346ea9844795be7c31da40ce5b60d4876309b3)
both [full profiles](../docs/builds.md#choose-a-run) used Blood v0.0.19,
`BLOOD_NO_VERDICT_CACHE=1` and two build workers. After the starter, pinned
sources and offline lock check, `scripts/test.sh` and `scripts/verify-models.sh`
passed on the native engine. With matching `scripts/build.sh dev` and
`scripts/build.sh release` outputs, `scripts/test.sh --integration` passed
the synthetic process trials including all 28 fixed reveal cases, owner
election, replacement, crash recovery and distribution exclusions.

| Target and evidence | Native results | Downloaded archive SHA-256 |
| --- | --- | --- |
| [Ubuntu 24.04.5 x86-64](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51297025273), Blood `5e13f0cd`, Clang 18.1.3 | 289 app tests and 7 model tests. [Downloaded headless check](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51297025273/job/158469724262) passed. | `6f9191fdbde591cd19b74570c578f0880f5bccd549bcce7c969d7fa5255e93c7` |
| [macOS 26.7.3 arm64](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51291352430/job/158443201543), Blood `54f5e63e`, Apple Clang 21.0.0 | 346 app tests and 7 model tests. Hidden GM, CLI catch-up during a draft, player loss, UI and puzzle probes passed. The downloaded ad hoc ZIP passed a separate local check on macOS 27.3.1 arm64. | `14e78964c6f96173a793f5608a66ad6acd3be1da02391b55cdc7c68e4fa14d5c` |

The [standalone checks](../scripts/ci/smoke.py) covered disposable create,
save and reopen, stale edits, private reads, publication and Debug denial.
The local Mac and a [fresh hosted Mac](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51291352430/job/158486332454)
both observed launcher AppKit startup. The ZIP and checksum file were
byte-identical across the build and verification jobs. These results
give no physical presentation, hardware, notarization or complete gate credit.

The [first Linux scan](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51281565081/job/158410403721)
failed on a fixable glibc advisory. Updating the runner's linked libraries
before the scan cleared that finding. Separately, two local cold Mac IPC
trials failed during concurrent gate creation. An instrumented disposable
probe observed `ENOENT` on the losing create. After the [Darwin fix](../pkg/ipc/posix.c)
48 fresh elections gave one ready owner and one busy reply. Three full
`python3 -B tests/ipc/run.py` trials passed, including identity replacement.

## Native package and owner

- At `f54e7c8`, a fresh Git archive passed 111 native tests, type/effect
  checks and lint with one argument-order advisory for `maps.envelope`.
  These included five sampled properties with eight cases each. This was
  a package suite before integrating storage.
- `7b8f691` adds [Blood storage](../pkg/storage/write.blood) and
  [the process check](../tests/native/storage.blood). The native suite passed
  12/12, including simulated write and sync cuts. An independent SQLite
  3.50.4 reader observed the old tuple before COMMIT and the new tuple
  after COMMIT on SIGKILL. WAL sizes were 70,072 and 103,032 bytes.
  A future schema visible only through a WAL was rejected without an
  inventory change. These observations do not qualify physical power loss.
- `48a1866` adds lock-bound campaign admission and offline copies.
  On `78abe9e`, the integrated storage, vault and lifecycle packages passed
  22/22 native tests. Lint reported the argument-order advisory on
  `storage.restore`. The commands below used a prepared checkout.
- `4f909c8` connects commands, durable key reconciliation, bounded history,
  access projection, subscriber state and explicit Presenter controls.
  Before the commit, a combined native suite passed 34/34 across engine,
  lifecycle, vault and sync. It covered rollback, retry authority, a restored
  epoch with an image and tombstone, and checkpoint invalidation on ID reuse.
- `41b6067` integrates the ordinary and Debug CLIs, owner and
  [campaign journeys](../tests/native/campaign.blood). See the targeted results below.

```sh
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1
scripts/blood check pkg/storage pkg/lifecycle pkg/vault
scripts/blood test --engine native pkg/storage pkg/lifecycle pkg/vault
python3 tests/storage/check.py
scripts/blood test --engine native pkg/engine pkg/lifecycle pkg/vault pkg/sync
```

## Separate evidence streams

[Presenter verification](../scripts/verify-models.sh) at `40e9355` uses
Blood's verification library only in a disposable workspace. The finite model
reported 188 states and 3,958 edges on the worker. Repeat its conformance and
generated cases separately from deterministic process trials. Its planted
early-delivery counterexample used an in-memory test implementation, so gate E
still requires real process reproduction and the clean control.

[Native UI probe](../scripts/check-ui.py) at `d32d0aa` ran with hidden
windows on the Mac in development and release modes. The isolated probe used
a synthetic owner, preserved text composition over three socket updates,
acknowledged two deliveries with one image redraw and blanked after owner
loss. It does not establish physical routing, human input, a production
window or a complete privacy claim. Gate D requires a separate Mac and
projector observation with an independent audience observer.

## CLI and owner integration

The current package format uses [Blood bsqlite](../pkg/storage/admission.blood).
The [regular CLI](../cmd/campaign/README.md), GM and lab use the same typed
operations against [one owner](../pkg/runtime/owner.blood). Each package is
independent. The [lab](../tests/native/host.blood) starts fresh synthetic data and
supplies the inherited test channel. Neither Debug nor test fixtures ship.

- `41b6067` passed the Linux ARM64 bsqlite crash/reopen and WAL-only future
  schema cases and the vault checks in a Debian 13.8 guest on ext4. The IPC
  probe stopped before execution because it inherited missing UI workspace
  paths. `2d1698d` gives that probe its own package list. The
  [next ARM64 run](#linux-arm64-beta) passed.
- `0c02275` includes [the audit cases](../tests/native/authority.blood) and corrections
  for a replaced record identity and a delayed acknowledgement. On the Mac,
  14 scoped history observations and 28 headless reveal cases passed using
  development binaries. Earlier worker runs covered seven campaign trials,
  34 recovery trials and seven Debug checks. These apply to the tested builds.
- `9c63f2d` protects map bytes during transfer, Undo/Redo, plan review and
  presentation. The integration candidate passed 55 native tests and
  [four media trials](../tests/native/media.blood), including a 97-part transfer.
  `f0744c3` adds bounded local PNG, JPEG and P6 import and verified P6 export.
  The combined CLI trial passed against the development owner.
- `d769a61` reports a missing receipt as `storage.corrupt` through automatic
  owner launch and preserves the package inventory. The runtime trial checked
  that a player receives no diagnostics environment. A disposable owner paused
  for 100 ms after bind reproduced a discovery failure while the mode changed
  from 0755 to 0600. The same check passed after the fix. The [regression](../tests/native/ipc.blood)
  distinguishes an in-progress bind from an unsafe socket without a lock holder.
- `bf1f1c1` combines worker I/O with proof binding and correlated media replies.
  A focused native run passed 19 tests across IPC, the remote client and the
  GM data worker, including eight samples for the fragmented frame property.
- `2d1698d` separates the fast checks and periodic process suite. On the Mac,
  `scripts/test.sh pkg/storage` passed 11 tests and reported the existing
  argument-order advisory on `storage.restore`. The extended fault sweep is opt-in.

These commands used a prepared checkout and synthetic packages. The full
smoke check required dev and release binaries built from the same sources.

```sh
scripts/test.sh pkg/remote pkg/gmdata pkg/ipc
python3 -B tests/cli/run.py build/release/campaign
python3 -B tests/recovery/run.py build/release --case J1-S.6-missing-receipt
python3 -B tests/runtime/run.py build/release
scripts/test.sh --smoke
```

## Native desktop and authoring

- `1ce2593` added the [read-only player](../cmd/player/main.blood) and the
  [Mac routing guard](../pkg/routing/routing.blood). The worker used a release
  build, four routing tests and three hidden Metal checks. No real audience
  display was activated. Private work requires a confirmed main display.
  Start requires one additional independent external display.
- `ba826c1` added [linked GM forms](../pkg/gmforms/state.blood). `a2a5e3b`
  includes the [map canvas](../pkg/gmmap/draw.blood), gesture release and
  [proposal review](../pkg/gmauthor/panel.blood). Worker tests passed for
  five form, eight canvas and six authoring cases. The Mill Lane design
  remains a proposed workflow. Apply stays with the GM.
- `4a8c50a` added [Finder launch](../cmd/launcher/main.blood), the shared
  private browser, [Activity and Settings](../pkg/gmactivity/view.blood) and
  [original Nine Lanterns](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/5849b663962047ef1a77facc5231fa55c234ba7f/cmd/puzzle/lanterns.ts). The launcher passed a synthetic
  Finder event check and an offscreen chooser check on the Mac. The initial
  puzzle smoke started a confined helper, played one turn and returned a
  24 by 24 RGB still. `332b57b` connects [game lifetime](../pkg/engine/puzzles.blood)
  to the owner's private Next. `a4fd9c2` uses retained, authorized Activity for
  Undo labels. Review and Publish remain separate GM actions.
- A worker smoke with an earlier owner followed a GM save and concurrent CLI
  rename without replacing a composing draft. Offscreen GM scenes show forms,
  map editing, Settings and the Presenter controls. These results concern
  synthetic input. Visible Finder launches, real input and projection remain manual.

## Deferred and manual checks

Keep the [acceptance procedures](../docs/architecture/journeys.md) for
exploratory beta testing. Real macOS keyboard, IME, clipboard, Finder and
accessibility behavior need human use. Physical D includes display switching,
independent video, timing, blanking, idle redraw and sustained play.
Power interruption, extensive fault sweeps, energy and performance measurements
need dedicated fixtures. A loaded 2048-square synthetic transfer once timed
out before acknowledgement. The receiver stayed blank. The Darwin owner now
requests a larger socket send buffer without extending the safety deadlines.
This is no performance or hardware guarantee. A later [Linux reproduction](render-observer.md)
separates the lab receiver and capture costs from those hardware checks.

Extended model, schedule and replay work stays outside the routine beta loop.
The finite Blood model is independent of OS behavior. Generated external
process replay, real leak shrinking and the clean control on both systems have
no passing claim. Retain a separate process driver only for behavior that
cannot be observed inside the model. See the later [hosted runs](#continuous-build-trials).

No legacy dialect is admitted. The retired v30 format is a research candidate.
An existing campaign needs prior permission, an agreed inventory and an
independent backup. Development uses only disposable fixtures.

### Native editing evidence gap

The [accepted requirements Q54–Q58](queue.md#native-editing) have no runtime
results. The [earlier beta](#beta-integration) and [driver comparisons](native-tests.md)
do not exercise these contracts. Record first runs by surface and target
using the [UI evidence procedure](../docs/architecture/verification.md#ui-completion).
Keep [generated process runs](../docs/architecture/presenter-checks.md#qualification-and-replay)
and [physical observations](../docs/architecture/display.md#private-editing)
separate. Neither a catalog reference nor a documentation check supplies a pass.

## Beta integration

- `18fdfc4` adds the [CLI record walkthrough](../cmd/campaign/README.md) and
  guarded `put`, `delete` and `--prepare`. The worker passed 21 native tests.
  `dec09f6` adds a contrasting background to map labels. Offscreen inspection
  of the preceding GM view had shown white text over light artwork.
- `fd0f2db` connects [the GM window](../pkg/desktop/window.blood) to
  [the data worker](../pkg/gmdata/worker.blood), [trusted controls](../pkg/desktop/control.blood)
  and [Undo/Redo confirmation](../pkg/desktop/history.blood). The worker
  exercised synthetic offscreen input. A safe-route change stops output and
  closes the helper. Loss of the control connection revokes the GM grant.
- A Mac development run with the integrated lab owner at `332b57b` hit the
  750 ms cold-start limit in `puzzle.start`. The owner returned
  `puzzle.unavailable` and published nothing. `5a0c7ee` starts the helper
  asynchronously with a five-second handshake, cancellation and no play
  or staging before readiness. Thirteen focused native tests passed.
- **Q30–31, J3-P.2.** With the development binaries at `5a0c7ee`, the
  [headless puzzle case](../tests/native/lanterns.blood) at `2611a51` passed.
  The owner refused ordinary control. The independent sink captured two
  deliveries, two acknowledgements and one blank. It observed the reviewed
  24 × 24 still after further private play. Finish invalidated the pending
  still before Resume and preserved Live after Resume. Only an explicit
  result edit wrote a note. See the local manifest under
  `build/evidence/reveal/J3-v819833r/`. Full confinement H and physical
  presentation D remain open. See [helper limits](../docs/architecture/puzzles.md).
- **Q16–23, Q33–36.** `1c88417` connects [Map notes](../pkg/gmforms/side.blood)
  to the same drafts as Records. [The hidden GM](../tests/gm/window.blood)
  exercised two-line native input, moved a pin with the CLI during typing
  and saw a quiet cue. The caret and focus survived. Both changes persisted.
  `e1d1c70` adds the Follow fade and reduced-motion behavior. `76ed904`
  joins blank maps, pins and tokens to Records. `dc88999` wraps the private
  notes preview and keeps name emphasis in place. The combined native run
  passed 34 tests. The inline inspector is available. Detached inspectors
  are unsupported. Keyboard, mouse, IME and monitor routing need human QA.
- **Q41, J1-M.9.** [The rollback test](../tests/native/debug.blood) at
  `5ecd191` passed with the development CLI and lab owner. A single
  `save.before_commit` failure left the original snapshot, history,
  receipt query, Activity and images unchanged. The comparison stayed
  available. The ordinary client could not Apply. Two identical trusted
  requests after failure produced the reviewed rows at revision two once.
- **Fast checks.** The Mac suite on `2611a51` executed 340 tests with no
  failures, including six sampled properties with eight cases each. The
  command exited 2 because it also selected 23 upstream `ui.app` tests
  without their internal FFI permissions. `260f95a` keeps type checks and
  lint on the application packages and selects the project's test files.
  The new list contained 346 project cases, zero refused. The focused
  command below passed six. Listing alone gives no runtime credit.

```sh
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1
scripts/test.sh cmd/gm pkg/puzzle
scripts/blood test --engine native pkg/engine/puzzles_tests.blood pkg/gmpuzzle pkg/puzzlerun
scripts/blood test --engine native pkg/desktop pkg/gmforms pkg/gmactivity pkg/gmmap/draw_tests.blood pkg/client/follow_tests.blood
python3 -B tests/reveal/run.py --release build/dev --dev build/dev --case J3-P.2 --specification docs/architecture/puzzles.md
python3 -I tests/gm/run.py build/dev build/dev
PYTHONPATH=tests python3 -B -m unittest lab.test_debug.Debug.test_j1_m9_apply_rollback_and_retry
```

The last command uses the release CLI by default. The first development
trial used `Trial(release="build/dev")` with the same test.

## Linux ARM64 beta

On 2026-12-23 UTC an offline Debian 13 ARM64 guest on ext4 built a clean
archive of `260f95a` with Blood v0.0.19 build `834b4810`, store `c0ae8ad1`,
Clang and LLD 19.1.7, glibc 2.41 and Python 3.13.5. The guest had no network
device or shared host folder. The [pinned bootstrap](../scripts/bootstrap-blood.sh)
and the former package preparation script used local archives.

The release owner and CLI passed discovery, media transfer, browsing, guarded
edits, diagnostics, stdio and restore. The isolated [IPC trial](../tests/native/ipc.blood)
exited successfully. Both ordinary access denial and the targeted one-shot
write failure passed after the dev build. The guest reported exit 0.
These Linux ARM64 observations preceded the [hosted checks](#hosted-beta-checks)
and [download trials](#continuous-build-trials).

```sh
scripts/build.sh release
python3 -B tests/cli/run.py build/release/campaign
python3 -B tests/ipc/run.py
scripts/build.sh dev
PYTHONPATH=tests python3 -B -m unittest lab.test_debug.Debug.test_j2_s6_ordinary_denial lab.test_debug.Debug.test_j2_s6_fault_targets_one_write
```

## Integration review

Independent reviews split Q01–Q53 across storage, interfaces, table privacy
and verification at `b3ad31d`. Follow-up review covered the integrated Map
and Records changes through `76ed904`. A final independent desk review of
the remaining changes at `2b90e2f` found no new beta blocker. It covered
Map forms, private comparisons, Activity, privacy and delivery scope.
Runtime observations are recorded separately below.

- **Q09.** The engine had a collector but no production caller. `1dccf6c`
  adds **Remove unused artwork** under GM Settings. Confirmation warns about
  unattached imports. Control, route and pending writes are checked before
  dispatch. Collection protects current, historical, proposed, staged,
  published and in-transfer media. There is no automatic retry.
- **Q18, Q36.** A pin label rebase could have restored an old position.
  The correction in `76ed904` preserves intervening movement and privacy
  changes. A malformed numeric paste now prevents saving until corrected.
- **Q48, J2-S.7–8.** A standalone log test did not establish owner behavior.
  `3b8134d` adds [the macOS process trial](../tests/native/mac_incident.blood).
  Development binaries returned `media.write_failed` from the ordinary
  RPC and CLI. Head, rows and receipt state stayed unchanged. With the owner
  down, text and JSON exported matching local reports. The [offline cases](../tests/native/diagnostics.blood)
  cover bounded logs separately. Full-volume failure, locale, upgrade and
  damaged-log cases across all interfaces remain unqualified.

## Paired Mac builds

On 2026-12-23 UTC the release build at `260f95a` and development build at
`5ecd191` had identical application and build sources. The release contained
the CLI, owner, launcher, GM window, player and puzzle helper. Development
also contained the Debug CLI and lab owner. The commands below ran on the
Mac described under [tested tools](#tested-tools-and-targets). All packages
and user actions were synthetic.

- **Q01, Q04–06, Q13–15.** The smoke suite passed CLI discovery, media,
  browsing, guarded edits, diagnostics, stdio, restore and missing-receipt
  rejection. The owner process trial passed launch, scope, control loss,
  lock replacement, crash recovery and handshake expiry. The app bundle's
  own CLI and owner reopened a newly created 23-record campaign with two
  sessions, a map, fog, three pins, three NPCs and one encounter.
- **Q45–48.** The distribution scan checked the Mac plist, six executable
  hashes, linked components, symbols and test-only exclusions. Ordinary
  dev and distribution endpoints refused Debug. A targeted fault rolled
  back one matching write. The separate J1-M.9 Apply retry and J2-S.7
  offline diagnostics tests passed against the release CLI. See
  [remaining diagnostic limits](#integration-review).
- **Q46 follow-up.** The standalone executables at `afadd1e` passed
  signature checks. The assembled app failed because the launcher did
  not seal its resources. The revised [Mac packaging](../scripts/build.sh)
  uses only ad hoc signing and verifies the staged bundle before installation.
  The [distribution regression](../tests/native/distribution.blood) failed on
  the original app and passed on a temporary bundle made from those same
  executables. Changing the temporary embedded manifest caused strict
  verification to fail as expected. Independent review cleared the fix.
  This supplies no Developer ID, notarization or physical launch claim.
- **Q26.** The release CLI, development lab owner, trusted test GM and
  ordered receiver passed six selected J3 cases. The local manifest is
  `build/evidence/reveal/J3-8wxagtdb/manifest.json`. These are fixed cases.
  The seventh step and additional variants were outside this run.
- **Q31, Q44.** J3-P.2 passed with the real Mac helper and the headless
  receiver. The structural trial produced different private geometry with
  the same five deliveries and redraw decisions for each hidden path. It
  also checked a 256 × 256 fog edit and card previews. See
  `build/evidence/reveal/J3-edcs0rxb/manifest.json` and
  `build/evidence/render/J3-M-dytqdv3m/manifest.json`. The large-image
  option, projector and full performance trial were excluded.
- **Q05, Q17–18, Q22, Q36.** A regression at `2b90e2f` reproduced internal
  condition keys in the encounter comparison. After the fix, 12 native
  tests passed with zero lint findings. The [integrated hidden window](../tests/native/mac.blood)
  built from that revision passed with the paired CLI and lab owner. It
  retained the two-line draft, focus and caret through an external pin
  move, showed the quiet cue and saved both edits. This test never arms
  the player. Combined GUI, CLI and ordered Pause remains a manual check.

```sh
export BLOOD_NO_VERDICT_CACHE=1 BLOOD_JOBS=1
scripts/build.sh release
scripts/build.sh dev
codesign --verify --deep --strict "build/Campaign GM.app"
scripts/test.sh --smoke
PYTHONPATH=tests python3 -B -m unittest lab.test_debug.Debug.test_j1_m9_apply_rollback_and_retry
python3 -B tests/diagnostics/trial.py build/release
python3 -B tests/reveal/run.py --case J3-P.2 --specification docs/architecture/puzzles.md
python3 -B tests/render/run.py
scripts/test.sh pkg/gmforms pkg/gmactivity
python3 -I tests/gm/run.py build/dev build/release
```

## Open work

Use the [progress guide](README.md#where-to-resume) and [queue](queue.md)
for remaining work. No representative campaign or legacy import is approved.

## Local branches

This table records work allocation before the [beta squash](#hosted-beta-checks)
on 2026-12-23 UTC. The original worker tips were ancestors of `codex/dev`.
New work does not require these local branches.

| Area | Branches |
| --- | --- |
| Integration, progress and checks | `codex/dev`, `codex/ledger`, `codex/ci` |
| GM forms and Linux | `codex/qualification`, `codex/linux` |
| Owner, IPC, storage and package lifecycle | `codex/runtime`, `codex/ipc`, `codex/storage`, `codex/package`, `codex/mediatest` |
| Records, launcher, puzzle view, history and access | `codex/model`, `codex/history`, `codex/audit` |
| Protocol, clients and recovery | `codex/wire`, `codex/cli`, `codex/sync`, `codex/client` |
| Live maps and proposed authoring | `codex/maps`, `codex/structure`, `codex/roads`, `codex/artwork`, `codex/bench` |
| Presentation, diagnostics and independent tests | `codex/presenter`, `codex/diagnostics`, `codex/debugdriver`, `codex/verification`, `codex/replay` |
| Blood desktop, player and puzzles | `codex/desktop`, `codex/player`, `codex/puzzle` |
