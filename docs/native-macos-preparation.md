# Native macOS engineering build

Linux remains the existing release qualification baseline; macOS is the
intended primary local-use platform. This prepares an unsigned Apple
Silicon candidate for local qualification, not a distribution artifact or a
claim that macOS has already passed. Native macOS access is required to run
the build and OS-dependent checks; the current cloud host is Linux.

## Build on a supported Apple Silicon host

Use a clean committed checkout with the pinned Rust 1.100.1 toolchain, Xcode
command line tools and Python 3.11 or newer. The separate
[GitHub Actions workflow](../.github/workflows/native-macos.yml) performs
locked default/all-feature tests, strict Clippy, fresh release builds, exact
staged-host RPC schemas and archive verification on a native Apple Silicon
runner. It supports manual dispatch and relevant pull requests; the
`run_gui_replays` manual input is optional and does not qualify physical
Mac behavior. The desired revision must first be authorized for publication;
the workflow has not been executed on the port branch.

For local engineering use, from the repository root, ensure no previous
release outputs for this checkout can be reused (a separate clean checkout
is recommended):

```sh
scratch=$(mktemp -d)
revision=$(git rev-parse HEAD)
# Example provisional engineering floor, not a tested support promise.
export MACOSX_DEPLOYMENT_TARGET=15.0
test -z "$(git status --porcelain)"
CARGO_TARGET_DIR="$scratch/headless" cargo build -p campaign-cli --bin campaign --release --locked --no-default-features \
  --message-format=json > "$scratch/host.jsonl"
CARGO_TARGET_DIR="$scratch/native" cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native \
  --release --locked --no-default-features --message-format=json > "$scratch/native.jsonl"
python3 scripts/stage-macos-native.py --host-log "$scratch/host.jsonl" \
  --native-log "$scratch/native.jsonl" --source-revision "$revision" \
  --expected-deployment-target "$MACOSX_DEPLOYMENT_TARGET" --output "$scratch/manager"
python3 scripts/stage-macos-native.py --verify-stage "$scratch/manager"
```

The stage tool requires terminal successful fresh optimized Cargo artifacts
without workspace features and actual native-architecture Mach-O files.
The stage contains `Campaign GM.app/Contents/MacOS/{campaign,campaign-native}`,
a minimal app Info.plist, project Apache-2.0 LICENSE, README, file hashes and
build metadata. It verifies all hashes and exact payload paths and performs
a private synthetic CLI create/save/close/fresh-open journey. The GUI binary
uses only its own regular sibling inside the macOS bundle; ambient overrides
and checkout-debug fallback are refused. The stager verifies exact thin
Mach-O architecture, OS minimum, SDK and linked-library evidence; this is not
proof of actual minimum OS support. The tool does not launch the GUI, sign,
notarize, install, register associations, or modify user data. The optional
`--experimental-document-ingress` flag adds document-type declarations to a
separate owner-approved local test stage only. Finder/LaunchServices exposure
may influence associations even with Alternate rank, so default stages and
CI do not use it.

On the actual macOS host, verify the stage hashes, launch the app manually
with no development flags, and follow the
[physical acceptance checklist](native-physical-qualification.md). Include
native Metal adapter/rendering, menu and shortcut conventions, permissions
for accessibility/file dialogs, independent window lifecycle, display
placement, mixed Retina/non-Retina scale and actual projector behavior.
Record pass/fail for each requirement and any minimum OS/deployment target
limitations. Intel macOS, signing/notarization, hardened-runtime policy,
installer/default document associations, notices and redistribution remain
separate work.

Portable verification of staging logic:

```sh
python scripts/test-stage-macos-native.py
```

These unit tests use placeholder bytes for stage layout and parser checks;
they are not Mach-O or macOS execution evidence.

The workflow also prepares `macos-arm64-app-zip`, a GitHub Actions artifact
containing `Campaign-GM-arm64.zip` and its SHA-256 receipt. The inner ZIP is
created with native `ditto`, extracted independently and verified against the
exact stage (including executable permissions) before upload. Download the
artifact, extract the outer ZIP, check the inner archive hash, then extract
with Finder or `ditto -x -k`. From the extracted artifact directory:

```sh
shasum -a 256 -c Campaign-GM-arm64.zip.sha256
ditto -x -k Campaign-GM-arm64.zip ./Campaign-GM-test
open "./Campaign-GM-test/campaign-macos/Campaign GM.app"
```

The resulting `campaign-macos` folder includes
`Campaign GM.app`, the stage manifest and notices. This is an unsigned local
engineering artifact, not a notarized public distribution. Use only synthetic
campaigns or independently verified backups for qualification. Do not disable
Gatekeeper globally; if macOS blocks an unsigned build, stop and use a trusted
local build or the normal per-app security approval flow after verifying the
artifact and source. Preserve both bundled executables together.
