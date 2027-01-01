# Build and release

## Local development

Build from the repository root. The supported application toolchain is Blood
v0.0.30, Git, `jq`, OpenSSL and the native platform tools. On macOS, use Apple
Silicon with Xcode Command Line Tools. Linux builds are headless.

```sh
scripts/bootstrap-blood.sh
scripts/check-blood.sh
scripts/blood pkg fetch
scripts/verify-models.sh --fetch  # only needed for model verification
```

`scripts/blood` checks the selected compiler and its bundled standard library
before invoking Blood. `scripts/bootstrap-blood.sh` installs the verified
platform archive under `build/blood`; it compares an existing install and
does not replace a different one. Keep the committed package locks unchanged
when fetching dependencies.

Use focused checks while editing. A focused package path allows eligible
Blood verdict reuse. `BLOOD_NO_VERDICT_CACHE=1` forces a fresh run; the
no-argument full test path, model checks and native process trials use
uncached native tests. Puzzle-affecting targets validate pinned puzzle
sources and catalogs.

```sh
scripts/test.sh pkg/presenter
BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh pkg/presenter
scripts/test.sh
scripts/verify-models.sh --focused
```

Build development and optimized outputs with `scripts/build.sh dev` and
`scripts/build.sh release`. The development build includes lab-only tools.
On macOS the release output includes `build/Campaign GM.app`; Linux release
output contains the owner and ordinary CLI. Keep `campaign-owner` beside the
CLI. The app and CLI share the local owner. `CGM_BUILD_NUMBER` can assign a
release build number; local unassigned numbers are fingerprints and are not
distribution identifiers.

## Qualification

Use synthetic disposable data. At integrated milestones, fetch the package
and model graphs, confirm lockfiles did not change, run the full uncached test
path, verify models, build both modes and run process trials against those
builds:

```sh
scripts/blood pkg fetch
scripts/verify-models.sh --fetch
scripts/blood pkg lock --offline
scripts/trial-probe.sh --check-locks
git diff --exit-code HEAD -- ':(glob)**/package.lock'
scripts/test.sh
scripts/verify-models.sh
BLOOD_JOBS=1 scripts/build.sh dev
BLOOD_JOBS=1 scripts/build.sh release
scripts/test.sh --integration
```

## Process trials

Build both modes first. Run one trial at a time with disposable synthetic
fixtures. Choose a [suite and cases](../tests/native/main.blood). Omit
`--case` for the entire suite. For [supported suites](../scripts/trial.sh),
put trusted `--dev DIR --release DIR` overrides before case selectors.
Smoke uses local binaries and is included in integration.

```sh
scripts/test.sh --trial reveal --case J3.1 --case J3.5-paused
scripts/test.sh --trial history
scripts/test.sh --trial media
scripts/test.sh --trial generated --case watermill
scripts/test.sh --smoke
```

Require exit zero, `complete: true` and every selected case passed in
`build/evidence/native/run-*/manifest.json`. Check inputs, event and capture
hashes. Keep traces private and out of Copy Diagnostics. Exit 125 means
shutdown is uncertain. Investigate any retained fixture before reusing it.

Keep `build/trials` with generated evidence. Replay on the original checkout
with identical inputs, builds and case selection, for example
`scripts/test.sh --trial generated --replay run-XXXXXXXX --case watermill`.
For model failures retain compiler and source hashes, paths, schedules,
actions and observed differences. Decode `bt1_` walk tokens with the
[model decoder](../tests/verification/core/walk.blood). Blood runner replay
applies to runner-generated properties. Bounded walks and paired schedules
give evidence only for the exercised states and orders.

For hidden GM workflows use `--trial gm-offscreen` on Linux or `--trial gm`
on macOS with Metal. On macOS use `--trial puzzle` and `--trial gate-h`
for puzzle qualification. Run `--trial incident` unprivileged. Keep
[visible editing and accessibility checks](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues/63)
separate. Automated pixels and acknowledgements cannot establish physical
routing, hardware input, display latency or power use.

### Separate qualification

Record the exact revision, compiler, build hashes, target and results on the relevant
GitHub issue. Keep raw traces private. Use matching synthetic fixtures.

- With a synthetic campaign, shrink the launcher, GM window and detached editor
  horizontally and vertically to the native limits, then restore them repeatedly.
  Check keyboard focus, selection, drafts and pointer targets after each cycle.
  Verify hidden actions stay inactive and Live or paused output stays unchanged.
- On an awake Mac, check both CLI and GUI launch orders, private control loss,
  reconnect, stale callbacks, editor teardown and draft recovery. For the
  [Mac comparisons](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues/62),
  compare the same builds and fixtures with the reference drivers from `cc248596`
  in an isolated copy. Keep timeouts and skips in the results.
- For [physical display checks](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/issues/61),
  use a synthetic campaign and an independent observer. Rehearse side by side on
  one Mac, move Player View to an external display, enter and exit native fullscreen,
  then move it back. Check GM drafts and selection, switch Spaces while typing in
  another app, and confirm that no window follows or steals focus.
  Check Pause during CLI edits, live gestures, portrait return and emergency blanking.
  Verify that Player View never shows private material. Close and reopen it, then
  interrupt and reconnect the session. Each fresh session must stay blank until
  review and publication. Record unavailable hardware checks separately.
- Track permission revocation before an offer reply separately. The earlier
  unidentified trial remains on hold. Do not rerun it.
- Verify the pinned runner on Mac arm64 and Linux x86-64. Keep extended storage,
  process replay, concurrent schedules, privacy and performance results distinct
  from smoke passes.

## CI packages and releases

The [Campaign GM workflow](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/workflows/campaign.yml)
runs focused checks on pull requests and full qualification on pushes to
`main` and version tags. A manual run can select a platform and the `focused`,
`full` or `package` profile. Package profiles build archives and verify the
downloaded bytes, manifest, target architecture, dependencies and signature
or executable behavior on clean runners. Only a matching, approved version
tag publishes assets, and both platform verifications must pass.

macOS builds use an ad hoc signature. They do not use a Developer ID or notarization. See the [Mac quick start](../README.md#build-from-source).
