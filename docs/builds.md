# Download and verify Campaign GM

[Start here](../README.md) · [First session](beta.md) · [Release procedure](releases.md)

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

```sh
shasum -a 256 -c ./*.zip.sha256
ditto -x -k ./*.zip .
codesign --verify --deep --strict "Campaign GM.app"
open "Campaign GM.app"
```

Keep the bundle intact. You can move it to Applications in Finder.
Disconnect the projector and use a new disposable campaign for the
[first session](beta.md). For the [CLI examples](../cmd/campaign/README.md),
use `export PATH="$PWD/Campaign GM.app/Contents/MacOS:$PATH"` before moving the app.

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

The pinned [Rune package](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/pkg/ui/package.blood)
has Wayland/X11 and wgpu/Vulkan host code. Campaign GM's [Finder launcher](../cmd/launcher/package.blood),
[display routing](../pkg/routing/package.blood) and [confined puzzle helper](../cmd/puzzle/package.blood)
require AppKit, CoreGraphics and Mac-specific isolation. Linux desktop, player windows and
puzzle delivery are unsupported. The headless tests give no desktop evidence.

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
| `full` | Every push to main and matching version tags | Seven Presenter model checks, full process suite including the smoke cases, storage simulation, supported native probes, packaging and download verification |

Superseded PR runs cancel. Each platform can produce a verified download
while the other is still running. Releases require both. If a runner was
never assigned, rerun that job in Actions. Retrying only a verification job
reuses its original one-day candidate while available. The
[documentation workflow](../.github/workflows/docs.yml) checks diff whitespace,
local links, matrix routes, coverage and progress on PRs and main. Blood 0.0.19
has no formatter. The existing `test (ubuntu-24.04)` and `Documentation checks`
names remain. Replace `test (macos-15)` with `test (macos-26)` in any
required checks. The original image repeatedly failed to acquire a hosted
runner during [validation](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/actions/runs/51304794945).
If a ruleset required the retired
`Journey contract changes (informational)` check, remove it and require
`Documentation checks` instead.

## Reproduce the checks

Start with [the source build](../README.md#build-from-source). On Ubuntu 24.04
use Python 3, Clang 18, LLD 18 and OpenSSL headers (`libssl-dev`). Put
`/usr/lib/llvm-18/bin` first on PATH. On Mac use Xcode Command Line Tools
and the system `/usr/bin/sandbox-exec`. From a clean checkout with the pinned
compiler selected, use these steps in place of the release build and launch.
Process checks need the system SQLite runtime (`libsqlite3-0` on Ubuntu)
as an independent test oracle. The app uses pure Blood bsqlite.

```sh
scripts/check-blood.sh
scripts/prepare.sh
scripts/blood pkg lock --offline
(cd tests && ../scripts/blood pkg lock --offline)
git diff --exit-code HEAD -- package.lock tests/package.lock
python3 scripts/check-coverage.py
python3 scripts/check-doc-links.py
python3 -I scripts/puzzles.py --check
python3 -B -m unittest discover -s scripts/ci
scripts/test.sh
BLOOD_SRC="$PWD/build/blood-src" scripts/verify-models.sh --focused
BLOOD_JOBS=1 scripts/build.sh dev
BLOOD_JOBS=1 scripts/build.sh release
scripts/test.sh --smoke
```

For full checks omit `--focused` and replace `--smoke` with `--integration`.
Both modes need the existing dev and release builds. Keep the same
[build number](beta.md#building-and-checking-changes) throughout. The
[native driver](../scripts/trial.sh) runs the [process suites](../tests/native/README.md)
sequentially on disposable fixtures, including create/save/reopen, recovery,
owner races, permissions, private output, Pause, reconnect, blanking and rollback.
Full runs check [evidence hashes](../scripts/ci/integration.py), both render sizes,
the extended storage simulation and applicable Mac comparisons. See the
[model bounds](../tests/verification/README.md). Run just the affected boundary
with e.g. `scripts/test.sh --trial ipc` while developing.

On Mac, focused CI follows smoke with `scripts/test.sh --trial puzzle` and
`scripts/test.sh --trial gate-h`. Full integration runs both, the hidden GM
workflow when Metal is available, and the Mac comparisons. Both profiles run
the original bundle comparison below. Use an unprivileged account. See the
[remaining comparison criteria](../tests/native/mac-comparison.md).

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

- [Blood's archives](../scripts/bootstrap-blood.sh) and [SDK source](../scripts/blood-sources.sh)
  have separate pins. Download caches are keyed by runner, architecture,
  compiler, lock and build inputs. Only main populates them. Every hit is
  hashed again. No compiler store or test verdict is restored.
- The [app lock](../package.lock) and [driver lock](../tests/package.lock)
  currently contain no external resolutions. The SDK packages are verified
  workspace copies. Regenerate the affected lock offline after intentional
  dependency changes and review the diff.
- [Blood puzzle packages](puzzle-authoring.md) are reviewed workspace source.
  The [registrar](../scripts/puzzles.py) generates the display catalog and helper
  registry. Build and test entry points check both against the immutable
  [release pins](../scripts/puzzles.lock.json) before compiling. Only the helper
  links the game rules in the distribution.
- The infrastructure job verifies tool downloads and runs actionlint,
  ShellCheck and [zizmor](https://docs.zizmor.sh/audits/#known-vulnerable-actions).
  [Trivy](../scripts/ci/scan-linux.sh) scans recognized dependency manifests
  and the Ubuntu packages providing the linked Linux libraries. The runner
  explicitly updates glibc and OpenSSL before building and scanning. The native
  scan reports findings and blocks high or critical issues with available fixes.
- Blood packages and vendored native code have no comprehensive advisory
  coverage here. Apple system frameworks and a user's installed Linux libraries
  are outside the hosted scan. Review upstream changes and OS security updates
  separately. A matching SHA-256 alone provides no vulnerability assessment.

Next → [Signing and releases](releases.md) · [Evidence rules](architecture/verification.md#what-counts)
