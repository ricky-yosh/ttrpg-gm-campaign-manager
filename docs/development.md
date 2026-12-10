# Development commands

## Active native Rust development (Linux first)

The standalone headless workspace is the repository root. The native Rune GUI
is a separate nested workspace, keeping graphics/UI dependencies out of the
headless core. For API and package examples see [Headless development](headless-development.md);
for actual GUI workflows, platform dependencies and acceptance scripts see
[Campaign Native](../apps/campaign-native/README.md). The
[migration checklist](rust-migration-checklist.md) is the current evidence and
parity ledger; historical prototype sections in feature docs are not claims of
current implementation or release readiness.

From the repository root, build the default general application host and run
its capability discovery or the native GUI:

```sh
cargo build --locked -p campaign-cli --bin campaign
./target/debug/campaign describe
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  cargo run --locked --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native
```

`CAMPAIGN_HOST` explicitly selects the general application host for development;
the staged native package resolves its sibling `campaign` executable. A
custom Cargo target directory requires the corresponding exact executable path.
No React, Vite, Node or Tauri runtime is required for the native application.
The separate development diagnostics binary/fixture modes are opt-in for
synthetic acceptance only; do not enable them in distribution builds.

Required Rust checks from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --all-features --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --locked -- -D warnings
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --all-features --locked -- -D warnings
cargo fmt --manifest-path apps/campaign-native/Cargo.toml --all -- --check
```

All-feature *checks* exercise development-only code; they are not release build
commands. Verify actual input, file pickers, rendering and separate player-window
behavior with the relevant native scripts and independent CLI readback,
not compilation alone. [Linux distribution staging](linux-native-distribution.md)
describes the separate default locked optimized staging/test workflow and
remaining release gates. Virtual X11 verification does not establish physical
multi-monitor, Wayland, Windows or macOS acceptance.

Use only disposable synthetic packages or verified copies during migration.
New native campaigns remain unsaved until explicit Save; guarded editor
workflows require an accepted edit and explicit Save before new public content
can appear, and unresolved preview/dedicated drafts require Apply or Discard.
The native app supports explicit verified Save Copy and immutable recovery checkpoint
workflows; do not substitute the legacy autosave behavior described below or
copy only `campaign.sqlite` without its package assets. Existing original
campaigns and the legacy code remain preserved until verified cutover.

## Legacy React/Tauri reference development

The following commands apply to the retained compatibility/reference app, not
the active native implementation. Run them from the legacy app directory:

```sh
cd ttrpg-gm-cm-app
```

### Run and build

- `pnpm install` installs the frontend and Tauri CLI dependencies. Run this after cloning or when dependencies change.
- `pnpm dev` starts only the Vite frontend in a browser.
- `pnpm tauri dev` starts the desktop app and its frontend dev server.
- `pnpm build` type-checks and builds the frontend into `dist/`.
- `pnpm lint` runs Oxlint on the frontend code.
- `pnpm test` runs TypeScript business-logic tests with Node's built-in test runner.
- `pnpm tauri build` builds the desktop app and its distributable package.

These are the Tauri CLI's standard development and build commands; see the [Tauri project guide](https://tauri.app/start/create-project/).

### TypeScript tests

Use Node's built-in `node:test` runner for focused TypeScript business-logic tests. Tests live in `tests/*.test.mjs` and can import app `.ts` modules directly through Node's native TypeScript stripping; run them with `pnpm test` from the app directory. Keep logic tests independent of the Tauri UI when possible. Use a browser or end-to-end test tool only when behavior depends on rendering, layout, or real platform integration.

### Inspect React components in the Tauri desktop app

The shortcuts are defined in `ttrpg-gm-cm-app/package.json`. On macOS, use the standalone React Developer Tools app to inspect React components, props, and state in the Tauri window.

From the app directory, open React DevTools in one terminal:

```sh
pnpm devtools
```

This runs `pnpm dlx --allow-build=electron react-devtools`. It downloads the tool into pnpm's temporary package cache, allows Electron's installer to run, and opens the DevTools window. The tool is not added as an app dependency. Leave that terminal and window running.

Stop any existing Tauri development process, then start the app from a second terminal:

```sh
pnpm tauri:devtools
```

This runs `REACT_DEVTOOLS=1 tauri dev`, equivalent to `REACT_DEVTOOLS=1 pnpm tauri dev`. The environment variable enables Vite's connection script at `http://localhost:8097` before React loads. These environment-variable commands work in macOS/Linux shells.

DevTools initially shows **Waiting for React to connect**. Once Tauri loads, the **Components** tab shows the React component tree. Open an NPC panel to inspect `CharacterPanel`, `NpcGmReference`, `NpcPlayerDescription`, and `NpcNotesEditor`. Use the component picker to select UI in the Tauri window, or select a component in the tree to inspect its props and state.

Normal `pnpm tauri dev` leaves the connection disabled. Production builds exclude the connection script, even if `REACT_DEVTOOLS=1` is set.

If the first tool installation reports **Electron failed to install correctly**, use Node 22 or 24 for installation and check the active version with `node --version`. Node 26 can exit before Electron's ZIP extraction finishes, leaving a partial cached installation. If switching Node versions still reuses that broken pnpm cache, launch `npx --yes react-devtools` under Node 22 or 24 to install through npm's separate cache. Keep the same Tauri connection command.

See the [React Developer Tools guide](https://react.dev/learn/react-developer-tools) and [pnpm's build approval option](https://pnpm.io/cli/pnx#--allow-build) for the standalone connection and installer setup.

### Clean generated files

Usually no cleanup is needed. Use these when a build is stale or you need to reclaim space:

- `rm -rf dist` removes the generated frontend build. Vite recreates it on the next build.
- `cargo clean --manifest-path src-tauri/Cargo.toml` removes Rust build artifacts under `src-tauri/target/`. Cargo will rebuild them next time.
- `rm -rf node_modules && pnpm install` removes and reinstalls frontend dependencies if the install is broken. It does not remove the pnpm package store.

Cargo's clean command removes generated artifacts from its target directory; see the [Cargo clean reference](https://doc.rust-lang.org/cargo/commands/cargo-clean.html).

### Try legacy campaign persistence

Start the desktop app with `pnpm tauri dev` (restart it after adding Rust commands or plugins). Click **Save** to keep the sample campaign, or **New campaign** to create an empty one. On first Save, the native Save dialog starts with the campaign name and a `.campaign` file-type filter; the app attaches `.campaign` after the user accepts the name. The app creates a package folder containing `campaign.sqlite` and `assets/`. In a built and registered macOS app, Finder presents it as one item with **Show Package Contents** available for browsing. New campaigns are unsaved drafts until their first Save. Closing or switching away from unsaved work offers Save, Don’t save, and Cancel. Choose Close without saving to discard an accidental campaign without creating a file. Previously saved campaign files are retained.

Click **New NPC**, enter a name, then edit its notes. Insert an image with the note toolbar. Once a campaign file exists, edits autosave; the Save button also flushes pending changes. **Open campaign** reopens a saved package and restores its NPCs and workspace layout. For a legacy backup, wait for **Saved**, close the campaign and application so no writer is active, then ZIP the entire `.campaign` folder, including `campaign.sqlite`, `assets/`, and any SQLite sidecar files. Do not claim a live package ZIP is a consistent snapshot; prefer the native verified Save Copy workflow for migration testing.

Storage regression checks:

- From the repository root, `cargo test --workspace --all-features` checks portable image/note round trips, missing/corrupt assets, failed-save preservation, the Turso adapter, and the legacy persistence adapter. `cargo test --manifest-path src-tauri/Cargo.toml` from the app directory checks desktop-specific image conversion.
- `node --test tests/campaign-store.test.mjs` (Node 22.18+ with native TypeScript stripping, or newer) checks concurrent save requests, edits during a write, duplicate NPC names, canceled/failed opens, campaign isolation, discarded drafts, close cancellation, and autosave suspension through mocked Tauri IPC.

Frontend builds and browser UI checks do not exercise native file dialogs. For desktop verification, create two `.campaign` packages, add/edit NPCs and a local image, split their tabs, close/restart the app, reopen each campaign, and repeat after moving one folder. Check normal window close and canceling the first-save dialog as well.

## Selected native regression batches (Linux)

The synthetic regression runner executes a fixed, explicit selection of
checked-in verifiers against one pinned binary pair per report. Inspect the
registry first:

```sh
python scripts/verify-native-regressions.py --list
python scripts/test-verify-native-regressions.py
python scripts/test-summarize-native-regressions.py
```

The registry distinguishes three build profiles:

- `[mode=release]`: actual user-input X11 journeys against optimized, default-off
  native software. These do not need developer replay capabilities.
- `[mode=debug-replay]`: older controlled developer playback/screenshot tests
  that require the debug Rune replay flags; never ship this executable.
- `[mode=development-fixture]` or `[mode=development-fixture,replay]`:
  synthetic fixture-enabled builds. The latter is supported for historical
  fixture journeys that also needed debug replay. The current lifecycle
  and workspace cases use actual input. Never ship these executables.

Build from one frozen clean checkout and pin the general optimized host plus
three separate native executables before any journey. One way to make exact
synthetic sibling pairs is:

```sh
cargo build -p campaign-cli --bin campaign --locked --release --no-default-features
cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native --locked --release --no-default-features
cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native --locked --no-default-features
pairs=$(mktemp -d)
mkdir "$pairs/release" "$pairs/debug-replay" "$pairs/development-fixture"
cp apps/campaign-native/target/release/campaign-native "$pairs/release/campaign-native"
cp apps/campaign-native/target/debug/campaign-native "$pairs/debug-replay/campaign-native"
cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native --locked --no-default-features --features development-fixture
cp apps/campaign-native/target/debug/campaign-native "$pairs/development-fixture/campaign-native"
git rev-parse HEAD > "$pairs/source-commit.txt"
for profile in release debug-replay development-fixture; do
  cp target/release/campaign "$pairs/$profile/campaign"
  (cd "$pairs/$profile" && sha256sum campaign campaign-native > SHA256SUMS)
done
```

Supply hashes from those recorded build pins, not from an unverified binary
selected later. Select explicit homogeneous cases; an entire group can span
profiles, and a mixed selection is rejected. For example:

```sh
run_case() {
  profile=$1
  shift
  pair="$pairs/$profile"
  /usr/bin/python3 scripts/verify-native-regressions.py \
    --host "$pair/campaign" --native "$pair/campaign-native" \
    --native-profile "$profile" \
    --expected-host-sha256 "$(awk '$2 == "campaign" {print $1}' "$pair/SHA256SUMS")" \
    --expected-native-sha256 "$(awk '$2 == "campaign-native" {print $1}' "$pair/SHA256SUMS")" \
    --evidence "$pair/selected-regression" "$@"
}
run_case release --case docking --case shell-modes
run_case debug-replay --case records
run_case development-fixture --case lifecycle --case workspace
```

Use a different new evidence path for each successive shard. To combine all
reports from the same frozen registry, use the strict summary tool with the
three exact native pins and common host (repeat `--report` for each shard):

```sh
python scripts/summarize-native-regressions.py --source . \
  --host "$pairs/release/campaign" \
  --native "$pairs/release/campaign-native" \
  --replay-native "$pairs/debug-replay/campaign-native" \
  --fixture-native "$pairs/development-fixture/campaign-native" \
  --report "$pairs/release/selected-regression/report.json" \
  --report "$pairs/debug-replay/selected-regression/report.json" \
  --report "$pairs/development-fixture/selected-regression/report.json" \
  --output "$pairs/partial-summary.json"
```

These are illustrative selected shards, not a complete registry, so the
summary must report missing cases and not pass. Historical registries and
reports used only fixture/non-fixture partitioning; preserve those outcomes and
use the original frozen source with the compatible historical summary mode,
without `--replay-native`. Never relabel historical debug evidence as optimized.

Use new evidence directories outside the frozen source checkout. The runner
rejects a dirty checkout before starting, and stops if HEAD, its own script,
the tracked verifier files or checkout cleanliness changes during a batch.
Keep binaries unchanged throughout each run. X11 cases require Xvfb, xdotool,
xfwm4 and system Python with Gio/GLib; the runner allows explicit paths to X11
tools. Each case gets private configuration and evidence directories. The
report records executable/verifier hashes, declared profile/capabilities,
checkout identity, elapsed time, exit status and timeout; failures remain
failures. A runner hash check proves the passed bytes match caller-supplied
pins, not how arbitrary supplied binaries were built. Keep build provenance
alongside reports.
Some standalone X11 verifiers use separate child sessions and are deliberately
excluded from the batch runner pending uniform cleanup supervision. Run those
individually following their documented prerequisites. This batch is not
release qualification or evidence of physical monitor, mixed DPI or Wayland
acceptance.
