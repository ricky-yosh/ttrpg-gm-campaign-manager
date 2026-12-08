# Native macOS engineering build

Linux remains the first release platform. This prepares an unsigned Apple
Silicon candidate for local qualification, not a distribution artifact or a
claim that macOS has already passed. Native macOS access is required to run
the build and OS-dependent checks; the current cloud host is Linux.

## Build on a supported Apple Silicon host

Use a clean committed checkout with the pinned Rust 1.100.1 toolchain, Xcode
command line tools and Python 3.11 or newer. The separate
[manual GitHub Actions job](../.github/workflows/native-macos.yml) performs
the locked tests/Clippy and clean release builds on a native macOS runner.
It must be dispatched on the desired published revision; its creation is
not a completed hosted build.

For local engineering use, from the repository root, ensure no previous
release outputs for this checkout can be reused (a separate clean checkout
is recommended):

```sh
scratch=$(mktemp -d)
cargo build -p campaign-cli --bin campaign --release --locked --no-default-features \
  --message-format=json > "$scratch/host.jsonl"
cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native \
  --release --locked --no-default-features --message-format=json > "$scratch/native.jsonl"
python3 scripts/stage-macos-native.py --host-log "$scratch/host.jsonl" \
  --native-log "$scratch/native.jsonl" --output "$scratch/manager"
```

The stage tool requires terminal successful fresh optimized Cargo artifacts
without workspace features and actual native-architecture Mach-O files.
The stage contains `Campaign GM.app/Contents/MacOS/{campaign,campaign-native}`,
a minimal app Info.plist, project Apache-2.0 LICENSE, README, file hashes and
build metadata. It verifies all hashes and exact payload paths and performs
a private synthetic CLI create/save/close/fresh-open journey. The GUI binary
uses the same sibling-host lookup as Linux. The staging tool does not launch
the GUI, sign, notarize, install, register associations, or modify user data.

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
