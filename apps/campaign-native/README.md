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
- **GM workspace:** the host's semantic tab and pane tree is rendered with
  Rune-kit TabStrip and recursive SplitPane. Open NPCs, maps and the Characters/Maps
  directories, select tabs, drag to reorder, split the active tab horizontally
  or vertically, drag dividers, move tabs between panes, close/reopen, and
  use Back/Forward. Named arrangements support create/save/save-as/rename,
  switching with Save/Discard/Keep Editing, and confirmed revert/delete.
  Working layout changes checkpoint separately from campaign authoring.
  Reopening restores the accepted working arrangement and focused tab.
  The focused NPC editor owns the current draft; other split panes show
  read-only summaries. A dirty description blocks focus-changing workspace
  actions until applied/discarded, and ordinary workspace navigation never
  changes the Presenter.
- **Maps:** the Maps directory and focused map tab query the real host. The
  GM canvas decodes saved/imported artwork, draws actual GM pins, party and
  token anchors, supports fit/zoom/middle-drag/pinch with independently
  checkpointed camera state, and selects markers. A token drag requests the
  authoritative preview; Confirm movement commits one revision-checked
  move, or Cancel leaves the token unchanged. Bounded half-map reveal/conceal
  and selected-marker show/hide controls edit the working map. Save commits
  those edits before publication. The GM sees original artwork; use Presenter
  Live/Next to inspect the separate fog-redacted public rendering.
- **Presenter:** save the campaign, explicitly stage the selected **saved NPC
  or map** or a blank frame, and Play to open a separate independent player window.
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
  renderers for restored checkpoints. Maps render a separate, validated inline
  WebP projection and allowlisted public markers only, never the original GM
  artwork, private names, linked IDs or package paths.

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
apps/campaign-native/scripts/verify-workspace.sh
python3 apps/campaign-native/scripts/verify-map.py
```

The feature does not seed unless `CAMPAIGN_DEVELOPMENT_FIXTURE_PATH` explicitly
names a **new, unused** synthetic package folder. Existing paths are rejected.
Do not enable the feature in distributed builds. The headless verifier
creates its own separate temporary packages and exercises both ordinary
New/Save/Open input, the saved synthetic Presenter journey, and the actual
workspace split/reorder/navigation/restore journey. The workspace verifier
also opens its disposable packages in an independent CLI process to assert
the checkpoint tree and split ratio, rather than trusting rendered state.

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
Workspace captures:
[actual native X11 split and resized focus](evidence/workspace-x11-split.png),
[dirty draft guarded during tab navigation](evidence/workspace-draft-guard.png),
[named layout switch confirmation](evidence/workspace-layout-confirmation.png),
[vertical layout with independent live Presenter](evidence/workspace-final.png),
and [fresh GUI reopen](evidence/workspace-restored.png).
Map captures (real imported synthetic raster and real X11 pointer input):
[verified drag ghost and GM/Next split](evidence/map-x11-preview.png),
[held player map](evidence/map-x11-held-player.png),
[resumed player map](evidence/map-x11-resumed-player.png),
[paused GM Next](evidence/map-next-gm.png),
and [camera zoom checkpoint](evidence/map-camera-gm.png).
The map verifier uses a new synthetic package for each capture; Pillow verifies
both decoded public WebP and actual player screenshot pixels. No fixture feature
is required for the map journey. The earlier feasibility captures remain
historical evidence.

## Explicit limits

The production application still needs asynchronous request/transport handling
and host-disconnect/timeout recovery: this increment uses synchronous local
JSON-RPC and Rune reports measurable blocking in startup and save/presentation
operations. Path inputs are the initial lifecycle UI, not native file pickers.
There is no full rich-note editor, asset/portrait renderer, complete linked
record authoring, drag-to-edge/center cross-pane docking, native compact searchable
layout switcher and shortcuts, persisted non-map view scroll rendering, sidebar resize and independent
Presenter-mode workspace, full map creation/import authoring UI, arbitrary fog
painting/overlay, grid/calibration controls, pins/party editing, token source
placement, physical monitor targeting or complete Presenter map/presence
workflow yet. Map RPC and decode remain synchronous; debug software-rendered
stage and saved map refresh have been observed blocking for roughly 1.0–1.5 s.
Background host transport/raster decode is necessary before performance parity. Do not retire the existing
reference frontend until documented parity gates pass.

See [native feasibility plan](../../docs/rune-native-feasibility.md).
