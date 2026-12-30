# Download and verify Campaign GM

[Start here](../README.md) · [First session](beta.md) · [Development checkout](#development-checkout) · [Release procedure](releases.md)

Use a **verified** package for the exact commit and machine you want to test.
The application runs offline without Blood or a source checkout.

## Download a build

1. Sign in to GitHub. Open [Actions → Campaign GM](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/workflows/campaign.yml).
   Select a successful `main` push or a trusted manual run that built packages.
   Check its commit and the **verify** job for your platform.
2. Under **Artifacts**, download the matching `verified-Campaign-GM-…` artifact.
   Extract GitHub’s outer ZIP into an empty folder. Inside are the original
   archive, its `.sha256` file and a JSON build and verification manifest.
   Development downloads expire after 14 days. Ignore `unverified-` transfers
   and `diagnostics-` evidence. A [tagged release](releases.md) provides the three files directly.
3. Compare the manifest’s full commit, target, signing status and SHA-256 with
   the run and its verification summary. From that folder, check the inner
   archive **before** extracting it. Stop on any mismatch. A checksum detects
   changed bytes. Download only from a trusted run.

Failed build jobs retain synthetic input and result manifests separately
for troubleshooting. They exclude the raw event streams and player captures.

| Target | Inner archive | Included |
| --- | --- | --- |
| Apple Silicon, macOS 15+ with Metal | `Campaign-GM-<version>-macos-arm64-<sha>.zip` | Campaign GM.app with launcher, GM, player, puzzle helper, owner and ordinary CLI |
| Linux x86-64-v3, tested on Ubuntu 24.04 | `Campaign-GM-Headless-<version>-linux-x86_64-<sha>.tar.gz` | Owner and ordinary CLI, using system glibc and OpenSSL 3 |

### macOS

Disconnect the projector before opening the app.

```sh
shasum -a 256 -c ./*.zip.sha256
ditto -x -k ./*.zip .
codesign --verify --deep --strict "Campaign GM.app"
open "Campaign GM.app"
```

Use a disposable campaign for the [first session](beta.md). For the
[CLI examples](../cmd/campaign/README.md), run
`export PATH="$PWD/Campaign GM.app/Contents/MacOS:$PATH"` from the folder
containing the app. If you move the bundle to Applications in Finder, keep
it intact and update the path.

Development builds are **ad hoc signed**. macOS can block downloads without
a notarized Developer ID signature. Check the source, hash and manifest first.
Follow [Apple's guidance for a trusted app](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)
or wait for a notarized release. Keep system security protections enabled.

### Linux headless

```sh
sha256sum -c ./*.tar.gz.sha256
tar -xzf ./*.tar.gz
cd "Campaign GM Headless"
./campaign --help
scratch=$(mktemp -d "$HOME/cgm-trial.XXXXXXXX")
./campaign create "$scratch/Test.campaign"
./campaign --package "$scratch/Test.campaign" types
```

Keep `campaign-owner` beside `campaign` so the CLI can start it. Follow the
[guarded editing examples](../cmd/campaign/README.md#edit-with-version-checks)
on disposable data. Linux ARM64 remains a local headless development target.

The pinned [Rune package](https://github.com/anomalyco/blood/blob/635fdfc3b31d20361847ba01d5da6d3fd8193937/pkg/ui/package.blood)
has Wayland/X11 and wgpu/Vulkan host code. Campaign GM's [Finder launcher](../cmd/launcher/package.blood),
[display routing](../pkg/routing/package.blood) and [confined puzzle helper](../cmd/puzzle/package.blood)
require AppKit, CoreGraphics and Mac-specific isolation. Linux desktop, player windows and
puzzle delivery are unsupported. The [optional offscreen tests](../PROGRESS/rune-linux.md)
exercise GM logic and the chooser. They give no desktop qualification.

## Development checkout

Run commands from the repository root. Check `uname -sm`, `python3 --version`
and `scripts/blood --version`. Use Python 3 and **Blood v0.0.27**.

- **Mac app** — Use [Apple Silicon on macOS 15+](research/blood-macos.md#set-up-the-toolchain)
  with Xcode Command Line Tools 16.3+ for Rune. Puzzle trials use `/usr/bin/sandbox-exec`.
- **Linux headless** — On x86-64-v3 or ARM64, use Clang, OpenSSL headers
  and [`ld.lld` on PATH](research/blood-linux.md#observed-on-2026-12-26).
  [Ubuntu 24.04 CI](../.github/workflows/campaign.yml) uses Clang 18, LLD 18,
  `libssl-dev` and `/usr/lib/llvm-18/bin` first on PATH.

Install missing dependencies only with authorization.

**Upgrading a prepared checkout?** Prefer a fresh worktree. Old ignored
`pkg/{abi,bsqlite,color,gpu,image,motion,ui,verify}` copies conflict with the
workspace glob. The wrapper rejects them. Preserve them and any older
`build/blood` or `build/blood-src` trees. Never overwrite local changes.
Rebuild both modes before process trials. The shared default can stay unchanged.
The [0.0.27 release notes](https://github.com/anomalyco/blood/releases/tag/v0.0.27)
cover the new `.Random` capability on `bsqlite` and changes to Rune scroll and list layouts.

1. [`scripts/blood`](../scripts/blood) checks the compiler, complete bundled standard
   library and reported release for the host before each command. It selects an explicit `BLOOD_BIN`, then the project compiler
   `build/blood/blood`, then `~/.blood/toolchains/v0.0.27/blood` if the project
   compiler is absent. Any mismatch stops the command. Unset stale overrides.
   The wrapper sets `BLOOD_TOOLCHAIN=local` to keep Blood on that executable.
   Run [`scripts/bootstrap-blood.sh`](../scripts/bootstrap-blood.sh) once if
   needed. Check the selected executable with `scripts/blood --compiler-path`.
   [`scripts/check-blood.sh`](../scripts/check-blood.sh) tests the toolchain
   alone with a disposable starter in dev and release modes.
2. With Git available, run `scripts/blood pkg fetch` for the application,
   then `scripts/verify-models.sh --fetch` for model work. Use the same
   external package cache for subsequent commands. The [official guide](https://github.com/anomalyco/blood/blob/v0.0.27/docs/guide/packages.md)
   describes `BLOOD_PKG_CACHE`. No SDK source checkout is required.

For offline use, prefetch both graphs before disconnecting. Preserve the
complete package cache including the Git mirror. Set `BLOOD_OFFLINE=1` and
run `scripts/blood pkg fetch --offline` and `scripts/trial-probe.sh --check-locks`.
A cold cache needs network access first. For a local compiler archive use
`scripts/bootstrap-blood.sh path/to/archive.tar.gz` with the same
[digest verification](../scripts/verified-archive.sh).

### Edit Blood

Read `share/skill/SKILL.md` under the selected compiler directory. Check
features against its `share/skill/references/language.md` or run
`scripts/blood guide language`. Use the pinned release for language and API checks.
Follow adjacent code and the capabilities in
`package.blood`. Borrow by default, use `mut` for exclusive access and `move`
for transfer. Declare services and failures with `needs` and `fails`. Use
refinements for meaningful constraints. Review [offline lock changes](#what-the-dependency-checks-cover)
when changing dependencies.

### Focused checks

Start with `scripts/test.sh pkg/presenter`, substituting the affected package.
The [test wrapper](../scripts/test.sh) clears `BLOOD_DB`, checks and lints
the selection and runs its `*_tests.blood` files, skipping `extended`.
Puzzle packages and their callers still check the catalog before compiling.
Explicit development targets use Blood's automatic engine and permit
eligible cached passes. An explicit engine disables reuse on 0.0.27. A cached pass gives no fresh execution evidence.
Use `BLOOD_NO_VERDICT_CACHE=1 scripts/test.sh pkg/presenter` for an uncached
native rerun. Packages without tests get static checks only.

With no arguments, the wrapper checks the puzzle pins and [development-only
test planner](../scripts/testplan/planner/main.blood), selects the host's
application packages and checks the [isolated driver](../tests/workspace.blood).
Full runs and process trials force uncached qualification. Keep
`scripts/test.sh` as the application entry point.

To narrow a regression, check the file first. The second command isolates one
case but skips the test wrapper's setup. Bare `blood` also skips the pin check.

```sh
scripts/test.sh pkg/presenter/receiver_tests.blood
scripts/blood test --engine native -k 'earliest safety deadline' pkg/presenter/receiver_tests.blood
```

Add regressions for changed rules and [properties](architecture/verification.md#properties-and-models)
for input ranges. Reuse [models and schedules](../tests/verification/README.md)
and keep [replay evidence](architecture/verification.md#what-counts).
For puzzle changes, keep [earlier releases](puzzle-authoring.md#share-and-update)
intact. Follow the [registration and pin checks](puzzle-authoring.md#register-and-run),
then run the [Mac trials](../tests/native/README.md#mac-comparisons) for
`puzzle`, `gate-h` and `gm` with both builds ready.

### Build and run

Run one build at a time. Keep the [ordinary CLI](../cmd/campaign/README.md)
beside its owner.

- `scripts/build.sh dev` adds the lab owner and [Debug CLI](architecture/debug.md)
  in `build/dev`. Only Debug help works alone. Neither tool ships.
- `BLOOD_JOBS=1 scripts/build.sh release` writes optimized binaries to
  `build/release`. On Mac, disconnect the projector and run
  `open "build/Campaign GM.app"` for a [first session](beta.md).

For [process trials](../tests/native/README.md), build both configurations from
the same checkout first. Use disposable synthetic fixtures only. Run one suite
at a time. Process checks use the system SQLite runtime (`libsqlite3-0` on Ubuntu)
as an independent oracle. The app uses pure Blood bsqlite.

### Build numbers

Keep `build/release/manifest.json` for each distribution. It records the
standalone binaries and the separately sealed Mac launcher. The [builder](../scripts/build.sh)
embeds the build identity in the Mac app, signs it [ad hoc](#macos) without an
account key and verifies the app and nested executables before replacing outputs.
See [Apple's code signing note](https://developer.apple.com/library/archive/technotes/tn2206/_index.html).

- [CI](../.github/workflows/campaign.yml) assigns a number below 40000000 per
  run and attempt, shared by both platforms.
- For manual distribution, set `CGM_BUILD_NUMBER` to an unused decimal number
  from 40000000 to 49999999 and reserve it against reuse.
- Unassigned local releases use a source and compiler fingerprint in
  50000000–99999999. Fingerprints can collide. Use assigned numbers for distribution.

## Choose a run

In [Campaign GM](../.github/workflows/campaign.yml) select **Run workflow**, the
branch, a profile and `all`, `macos` or `linux`. The default
[Apple Silicon image](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
is `macos-26`. Select `macos-15` for a manual run on the oldest supported OS.
The packaged binaries' deployment targets are checked separately.
Check the recorded OS before comparing results.
With the GitHub CLI, for example,
run `gh workflow run campaign.yml --ref main -f profile=full -f platform=all`.

| Profile | Automatic trigger | Work |
| --- | --- | --- |
| `focused` | Every pull request | Toolchain and dependency checks, app check, lint, native tests including properties, three focused Presenter model checks, dev and optimized builds, real process smoke |
| `package` | Manual only | Focused work plus packaging and verification of the downloaded archives |
| `full` | Every push to main and matching version tags | Eight Presenter model checks, full process suite including the smoke cases, storage simulation, cold fog reopen, supported native probes, packaging and download verification |

Superseded PR runs cancel. Each platform can produce a verified download
while the other is still running. Releases require both. If a runner was
never assigned, rerun that job in Actions. Retrying only a verification job
reuses its original one-day candidate while available. The
[documentation workflow](../.github/workflows/docs.yml) checks diff whitespace,
local links, matrix routes, coverage and progress on PRs and main.

<details>
<summary>Updating an older required-check list</summary>

Keep `test (ubuntu-24.04)` and `Documentation checks`. The default Mac job
changed from `test (macos-15)` to `test (macos-26)` after the older image
repeatedly [failed to acquire a runner](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51304794945).
Replace the retired `Journey contract changes (informational)` requirement
with `Documentation checks` if still present.

</details>

## Reproduce the checks

For documentation changes, run these [checks](../.github/workflows/docs.yml)
from the repository root. They require Git and Python 3 only.

```sh
git diff --check
python3 scripts/check-coverage.py
python3 scripts/check-doc-links.py
python3 -B scripts/test-coverage.py
```

The [coverage check](../scripts/check-coverage.py) compares requirement IDs,
scope, acceptance links and queue dependencies. It checks both directions
between the [matrix](architecture/matrix.md) and [catalog](design/README.md),
including each PNG and MP4, its [original mapping](design/inventory.md) and its digest. The catalog is development evidence. Keep it outside all [distribution archives](../scripts/ci/distribution.py). Media decoding is a separate audit check. Use `--focus Q18` with a requirement ID
to print one feature after validation. These checks give no runtime credit.

For focused app checks, start with a clean [development checkout](#development-checkout).
After checking the compiler and fetching both dependency graphs, verify the locks,
run the tests and build both configurations before the smoke suite.

```sh
scripts/blood pkg lock --offline
(cd tests && ../scripts/blood pkg lock --offline)
(cd scripts/testplan && ../blood pkg lock --offline)
scripts/trial-probe.sh --check-locks
git diff --exit-code HEAD -- ':(glob)**/package.lock'
python3 -I scripts/puzzles.py --check
python3 -B -m unittest discover -s scripts/ci
scripts/test.sh
scripts/verify-models.sh --focused
BLOOD_JOBS=1 scripts/build.sh dev
BLOOD_JOBS=1 scripts/build.sh release
scripts/test.sh --smoke
```

For full checks omit `--focused` and replace `--smoke` with `--integration`.
Both suites use the existing dev and release builds. Keep the same
[release build number](#build-numbers) throughout. The
[native driver](../scripts/trial.sh) runs the [process suites](../tests/native/README.md)
sequentially on disposable fixtures, including create/save/reopen, recovery,
owner races, permissions, private output, Pause, reconnect, blanking and rollback.
Full runs check [evidence hashes](../scripts/ci/integration.py), both render sizes,
the extended storage simulation, [cold reopen with eight large fog masks](architecture/service-checks.md#contract-and-delivery)
and applicable Mac comparisons. See the
[model bounds](../tests/verification/README.md). Run just the affected boundary
with e.g. `scripts/test.sh --trial ipc` while developing.

On Mac, focused CI follows smoke with `scripts/test.sh --trial puzzle` and
`scripts/test.sh --trial gate-h`. Full integration runs both, the hidden GM
workflow (`scripts/test.sh --trial gm`) when Metal is available, and the Mac
comparisons. Both profiles run the original bundle comparison below. Use an
unprivileged account with `PYTHONOPTIMIZE` unset. Keep each [Mac comparison](../tests/native/mac-comparison.md)
until the results agree on the same builds and inputs.

```sh
PYTHONPATH=tests python3 -B -m unittest -v lab.test_debug.Debug.test_j2_s6_release_artifacts
```

The [package verifier](../scripts/ci/distribution.py) needs a clean release build
whose revision matches HEAD. Use an unused destination under `build`.

```sh
python3 -I scripts/ci/distribution.py package build/candidate --commit "$(git rev-parse HEAD)"
python3 -I scripts/ci/distribution.py verify build/candidate --commit "$(git rev-parse HEAD)"
```

CI transfers the archive between fresh jobs. The verifier has no app source
or compiler. It checks the hash, contents, architecture, permissions,
dependencies and Mac signature, then runs the [standalone trial](../scripts/ci/smoke.py)
with a temporary home. The external manifest records the source suite
(`focused`, `full` or `local`) and the downloaded archive's smoke results.
The archive hash remains unchanged through download and release.

An AppKit startup result covers the launcher only. On a Mac runner without
Metal, the manifest reports `unverified-no-metal`. The launcher argument
check and owner/CLI trials still run. Hidden Rune tests need a Metal device.
[Manual display, focus and hardware QA](architecture/display.md) and
[deferred qualification](../PROGRESS/log.md#deferred-and-manual-checks)
remain separate from automated results.

## What the dependency checks cover

- [Compiler downloads](../scripts/bootstrap-blood.sh) retain archive and
  compiler/store checks. Only main saves the CI download cache. CI fetches
  packages separately before switching Blood offline. No verdicts are restored.
- The [application lock](../package.lock) records the release commit, package
  hashes and authority, including Rune's live relayout callback. Review
  `scripts/blood pkg lock` diffs after changing manifests. Keep the
  [verifier](../tests/verification/package.lock) isolated and the
  [driver](../tests/package.lock) and [planner](../scripts/testplan/package.lock)
  free of external dependencies. Staged [storage](../tests/storage/package.lock),
  [player](../tests/player/package.lock) and [Rune](../tests/rprobe/package.lock)
  probes use narrower graphs. Recheck those locks against the staged manifests
  before accepting dependency changes. Never grant unused FFI to reuse a lock.
- [Blood puzzle packages](puzzle-authoring.md) are reviewed workspace source.
  The [registrar](../scripts/puzzles.py) generates the display catalog and helper
  registry. Builds, full tests and focused puzzle checks verify both against the immutable
  [release pins](../scripts/puzzles.lock.json) before compiling. Only the helper
  links the game rules in the distribution.
- The infrastructure job verifies tool downloads and runs actionlint,
  ShellCheck and [zizmor](https://docs.zizmor.sh/audits/#known-vulnerable-actions).
  [Trivy](../scripts/ci/scan-linux.sh) scans recognized dependency manifests
  and the Ubuntu packages providing the linked Linux libraries. The runner
  explicitly updates glibc and OpenSSL before building and scanning. The native
  scan reports findings and blocks high or critical issues with available fixes.
  See the [local Ubuntu and Debian results](../PROGRESS/linux-dependencies.md).
- Blood packages and vendored native code have no comprehensive advisory
  coverage here. Apple system frameworks and a user's installed Linux libraries
  are outside the hosted scan. Review upstream changes and OS security updates
  separately. A matching SHA-256 alone provides no vulnerability assessment.

Next → [Signing and releases](releases.md) · [Evidence rules](architecture/verification.md#what-counts)
