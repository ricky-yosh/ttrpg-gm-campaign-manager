# Campaign Native — Rust migration

This incremental native Rune GM application uses the real Rust
`campaign serve` JSON-RPC host. The backend owns campaign state, validation,
persistence, Presenter transitions and player-safe projections. No React or
Tauri runtime is required by this nested workspace.

## Current workflows

- **New / Open / Save:** start with no campaign; create a named campaign or open
  an existing `.campaign` package through the labeled folder-path input. The
  first save requires an unused package folder; later saves always write the
  active package, never the Open-path input. Unsaved working changes and local
  text drafts are protected by explicit Save / Discard / Cancel choices on
  switching or ordinary window close. Failed opens retain the current working
  state and draft.
- **NPC authoring:** create/select NPCs, edit public descriptions, apply to the
  working copy or discard drafts, and save. The backend validates revisions.
  The GM-only notes excerpt is read-only in this slice.
- **Presenter:** save the campaign, explicitly stage the selected **saved NPC**
  or a blank frame, and Play to open a separate independent player window.
  Pause freezes Live while staged changes and saved edits update Next. The GM
  sees one clearly labeled preview at a time (View Live / View Next), defaulting
  to Next on Pause and Live on Resume/Stop; this choice does not publish.
  Resume publishes Next, Discard Next returns to held Live, New presentation resets
  the checkpoint, Stop or closing the OS player window performs the same
  persisted Stop action. Opening a package restores its stopped checkpoint;
  Play restores the saved Live frame (including a paused checkpoint). GM NPC
  selection does not change player output.
- **Player safety:** the player window receives only an owned, strictly decoded
  `presentation.live` frame. It never receives a GM record, selection IDs,
  campaign metadata or Presenter status; an unsupported frame shape fails
  closed. Current known public location/faction/inventory frames have textual
  renderers for restored checkpoints, but the stage controls are NPC/blank only.

The root Rust workspace and its CLI tests remain independent of the GUI's
pinned Rune/graphics dependency graph.

## Build and launch

From the repository root:

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --locked --all-targets --all-features -- -D warnings
apps/campaign-native/target/debug/campaign-native
```

Set `CAMPAIGN_HOST` to the exact `campaign` executable if the host is built in
a different directory. By default the app looks for a sibling executable,
then the repository's root `target/debug/campaign`. Production packaging
and native file pickers remain separate work.

## Synthetic development evidence

Default builds do not contain the former automatic synthetic fixture.
For reproducible development-only UI checks, build with the explicit
default-off feature:

```sh
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked --features development-fixture
apps/campaign-native/scripts/verify-headless.sh
```

The feature does not seed unless `CAMPAIGN_DEVELOPMENT_FIXTURE_PATH` explicitly
names a **new, unused** synthetic package folder. Existing paths are rejected.
Do not enable the feature in distributed builds. The headless verifier
creates its own separate temporary packages and exercises both ordinary
New/Save/Open input and the saved synthetic Presenter journey.

Set `CAMPAIGN_NATIVE_BIN` if the GUI is built elsewhere. The verifier requires
Python 3 and a functioning Rune graphics adapter (Linux Mesa software Vulkan
is sufficient). It captures screenshots and element/accessibility trees to a
temporary directory by default; pass an output directory to retain artifacts.
Use only disposable synthetic packages for verification, never original GM
campaigns.

Actual screenshots from the current slice:
[empty startup](evidence/lifecycle-default.png),
[dirty switch confirmation](evidence/lifecycle-pending.png),
[reopened campaign](evidence/lifecycle-reopened.png),
[paused GM inspecting Next](evidence/presenter-paused-gm.png),
[paused GM inspecting Live](evidence/presenter-paused-live-gm.png),
[held player frame](evidence/presenter-paused-player.png),
[resumed player frame](evidence/presenter-resumed-player.png),
and [native X11 OS-close result](evidence/presenter-x11-closed-gm.png).
The earlier feasibility captures remain as historical evidence.

## Explicit limits

The production application still needs asynchronous request/transport handling
and host-disconnect/timeout recovery: this increment uses synchronous local
JSON-RPC and Rune reports measurable blocking in startup and save/presentation
operations. Path inputs are the initial lifecycle UI, not native file pickers.
There is no full rich-note editor, asset/portrait renderer, complete linked
record authoring, campaign workspace docking, map UI, physical monitor targeting
or complete Presenter map/presence workflow yet. Do not retire the existing
reference frontend until documented parity gates pass.

See [native feasibility plan](../../docs/rune-native-feasibility.md).
