# Campaign Native — Rust migration

The native GM application uses Rune and a separate, owned `campaign serve`
JSON-RPC host. The host owns campaign state, validation, persistence and
player-safe projection; the GUI presents acknowledged state and local drafts.
The nested Cargo workspace keeps Rune and graphics dependencies out of the
headless workspace. No React, Node, or Tauri runtime is required.

For the active architecture see the [backend architecture](../../docs/backend-architecture.md).
The [product decisions](../../docs/product-readiness/decisions.md) and
[migration checklist](../../docs/rust-migration-checklist.md) define scope; the
[independent requirements audit](../../docs/native-requirements-audit.md)
records exact verification and partial or unverified behavior. The
[archived native guide](../../docs/history/native-readme-through-pr1.md)
preserves the earlier milestone descriptions, commands, and screenshots as
historical evidence, not current implementation status.

## Current workflows

- **New / Open / Save:** create an unsaved campaign, or open a portable
  `.campaign` package through the native lifecycle controls. The first Save
  requires an unused package folder; later saves write the active package.
  Save Copy creates a separate package. Guard unresolved changes with
  Save / Discard / Cancel when switching or closing; failed opens preserve
  the active state. Review automatic recovery snapshots separately from
  explicit Save. Restore is bounded and detached; Undo/Redo is session-only.
  See [recovery](../../docs/native-auto-recovery-proof.md) and
  [unapplied local buffer recovery](../../docs/native-unapplied-recovery-proof.md).
- **GM workspace:** browse exact records and directories, select tabs, split
  and arrange panes, use Back/Forward, and save or switch named layouts.
  Layout and view state checkpoint separately from campaign authoring.
  One unresolved local draft is guarded across supported focus and lifecycle
  changes; Apply updates working state, Save checkpoints it. See
  [workspace audit](../../docs/audit-ux-workspace.md) and
  [draft navigation](../../docs/native-draft-navigation-proof.md).
- **Records:** edit NPCs, locations, factions, items, sessions, threads,
  inventory, and their supported private links and artwork; canonical faction
  memberships and controlled public relationship permissions are distinct.
  NPC focal placement affects the GM dossier only; faction banners remain
  private. See the [record audit](../../docs/audit-records.md) and
  [private artwork proof](../../docs/native-private-artwork-v28-proof.md).
- **Fictional atlas:** import artwork, prepare and navigate maps, pins, markers,
  grids and fog with the implemented GM tools and separate player-safe
  projection. See the [atlas audit](../../docs/audit-atlas.md) for verified
  behavior and remaining interaction/performance coverage.
- **Presenter:** explicitly stage eligible saved content, Play, Pause, inspect
  Live or Next, Resume to publish Next, or Stop to clear the independent player
  window. GM navigation never stages player content. The player renderer
  consumes strict public frames, not private GM records. The temporary
  note-image spotlight requires preview and explicit confirmation; Pause
  preserves Live, and Clear removes the cue without creating a permanent
  Scene. The [projector audit](../../docs/audit-projector.md) and
  [note spotlight proof](../../docs/native-note-spotlight-v30-proof.md)
  describe the exact verified boundaries.
- **Host transport:** a serial worker keeps host calls and image decoding off
  the UI thread. Stop clears player output immediately and guards against
  delayed publication. Uncertain mutation outcomes are not replayed; review
  retained drafts, reconcile acknowledged state with an explicit read-only
  refresh where supported, and explicitly reopen after transport uncertainty. See the [architecture](../../docs/backend-architecture.md) and
  [large aggregate transport proof](../../docs/native-large-aggregate-transport-proof.md).

## Record search and archive

Search and Archive are GM workspace destinations. Search selects exact record
kinds and identities. Archive is the default removal workflow, preserving
historical references; restore an archived record before editing. Permanent
deletion requires explicit confirmation of effects and is not a privacy purge.
The [record audit](../../docs/audit-records.md) details lifecycle coverage.

### Explicit item and story-thread public cards (v24)

A separate public card starts private and has its own title, description,
and reveal permission. Apply card changes to working state, then Save
explicitly. Cards never inherit private dossier content. Only active, saved, explicitly revealed cards are eligible
for new exposures; an accepted Paused Live frame remains held until Resume.
See the [projector audit](../../docs/audit-projector.md) and original
[public-card milestone](../../docs/history/native-readme-through-pr1.md#explicit-item-and-story-thread-public-cards-v24).

## Private rich-note structure and formatting

The bounded rich-note editor supports explicit structure, formatting, range
and clipboard operations while preserving unrecognized note JSON. Private
typed mentions open exact GM records and automatically computed backlinks
remain GM-only. Local editor history and core working-state Undo/Redo are
separate from explicit Save. See the [note structure](../../docs/native-rich-structure-proof.md),
[rich fragment](../../docs/native-rich-fragment-proof.md), and
[private mentions](../../docs/native-private-mentions-v29-proof.md) proofs.
This is not a full continuous nested rich-text editor.

## Build and launch

From the repository root with the configured Rust toolchain:

```sh
cargo build --locked -p campaign-cli --bin campaign
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  apps/campaign-native/target/debug/campaign-native
```

`CAMPAIGN_HOST` explicitly selects the general host; adjust it and the GUI
path if using a custom target directory. With the variable unset, the GUI
looks for a sibling `campaign`, then its development fallback. Keep sibling
executables together when staging distribution builds.

The [development guide](../../docs/development.md) lists root workspace
checks. For the nested GUI workspace run the corresponding checks, explicitly
selecting the built host so real-host tests are exercised:

```sh
export CAMPAIGN_HOST="$PWD/target/debug/campaign"
cargo fmt --manifest-path apps/campaign-native/Cargo.toml --all -- --check
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --all-features --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --locked -- -D warnings
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --all-features --locked -- -D warnings
```

All-feature checks are not distribution builds. The separate
[Linux staging guide](../../docs/linux-native-distribution.md) builds the
committed source as an isolated optimized, default-off sibling pair.

## Synthetic development evidence

The [Rust CI workflow](../../.github/workflows/rust.yml) lists the Linux
Rune runtime and private X11 test dependencies (including software Vulkan,
Xvfb, xdotool, X11 tools, ImageMagick, AT-SPI, and system Python Gio/Pillow).
To reproduce the focused actual-input acceptance from the repository root,
build a fresh optimized, default-off sibling pair from the chosen clean source:

```sh
cargo build -p campaign-cli --bin campaign --locked --release --no-default-features
cargo build --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native --locked --release --no-default-features
pair=$(mktemp -d)
cp target/release/campaign "$pair/campaign"
cp apps/campaign-native/target/release/campaign-native "$pair/campaign-native"
git rev-parse HEAD > "$pair/source-commit.txt"
(cd "$pair" && sha256sum campaign campaign-native > SHA256SUMS)
/usr/bin/python3 apps/campaign-native/scripts/verify-optimized-candidate-x11.py \
  "$pair/campaign-native" "$pair/lifecycle"
/usr/bin/python3 scripts/verify-native-regressions.py \
  --host "$pair/campaign" --native "$pair/campaign-native" \
  --native-profile release \
  --expected-host-sha256 "$(awk '$2 == "campaign" {print $1}' "$pair/SHA256SUMS")" \
  --expected-native-sha256 "$(awk '$2 == "campaign-native" {print $1}' "$pair/SHA256SUMS")" \
  --evidence "$pair/workspace" --case docking --case shell-modes
```

The sibling verifier uses the exact real host, without development fixtures
or a proxy. The regression runner pins the binaries and records each actual
case outcome. See [profile-separated regression batches](../../docs/development.md#selected-native-regression-batches-linux)
for the complete synthetic registry and debug/fixture pins. The [regression case dispositions](../../docs/native-regression-dispositions.md)
keep original failures and targeted follow-ups distinct. Historical
screenshots and verifier commands remain indexed in the
[archived guide](../../docs/history/native-readme-through-pr1.md).

Use only disposable synthetic packages for verification, never an original
campaign. The older development-only fixture is default-off:
`--features development-fixture` enables it, but seeding additionally
requires `CAMPAIGN_DEVELOPMENT_FIXTURE_PATH` to name a new, unused synthetic
package folder. It must not be enabled in a distribution build. The separate
`campaign-debug` binary is also development-only and must not ship.

## Explicit limits

The [cutover readiness assessment](../../docs/native-cutover-readiness.md)
and [requirements audit](../../docs/native-requirements-audit.md) distinguish
verified slices from complete parity. Continuous nested rich editing,
full local draft rehydration, broader workspace/atlas UX and performance
coverage, and physical display acceptance remain incomplete. Private X11
software-rendered evidence does not establish physical projector, Wayland,
mixed-DPI, hotplug, or real desktop/IME behavior. Linux is the initial platform;
Windows and macOS follow later. Representative owner packages must be tested
only from verified backups. Third-party notices/redistribution and installer
policy remain release gates, and the puzzle runtime is separately deferred.
Keep the existing React/Tauri reference and original campaign data until
verified parity and owner-approved cutover.
