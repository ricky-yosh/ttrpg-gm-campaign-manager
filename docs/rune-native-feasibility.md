# Native Rune GUI feasibility plan

**Status: initial and incremental native GUI proofs have passed; full GUI
parity remains incomplete.** Native Rust/Rune is the current migration target. React/Tauri
remains a reference until the required workflows pass; the historical Blood
handoff is not the target. This document supplements the
[headless architecture](headless-core-plan.md#proposed-architecture) and its
[GUI feasibility gates](headless-core-plan.md#rune-feasibility-gates).

## Candidate toolkit and reproducible build

Rune means [anomalyco/rune](https://github.com/anomalyco/rune), the native
GPU-rendered Rust GUI framework, not the unrelated Rune scripting language.
An immutable candidate revision was retrieved from the upstream `dev` branch:

```
7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a
```

The upstream manifests declare Rune and Rune-kit version `0.0.1`, Rust edition
2024. This is a pre-release toolkit, not a stable semver dependency. The revision
is a candidate until the build and proofs below pass. Start with
[hello](https://github.com/anomalyco/rune/tree/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/examples/hello),
[core API and headless tooling](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/README.md),
and [Rune-kit](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-kit/README.md).

### Dependency patches

Use the same immutable Git URL and revision in both Rune dependencies and
every patch in the consuming GUI workspace root. Cargo does not inherit
dependency-level patch sections. At the candidate revision, Rune upstream
specifies exactly these nine:

```toml
[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a", features = ["native-file-dialog"] }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a", default-features = false }

[patch.crates-io]
winit = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
sctk-adwaita = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
parley_engine = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
wgpu-hal = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
naga = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
accesskit_windows = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
accesskit_macos = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
accesskit_unix = { git = "https://github.com/anomalyco/rune", rev = "7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a" }
```

Are all nine needed to compile a basic Linux hello? **Not all are compiled on
Linux**, but they are all required by upstream's supported dependency policy.
Source inspection, not an experimentally minimized build, establishes:

- Patched `winit` is a compile-time requirement for default Linux Wayland support:
  Rune calls the added `WindowExtWayland::content_corner_radius` method in its
  [surface code](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/surface/corners.rs).
  Patch `sctk-adwaita` with it because patched winit calls the added frame API.
- `accesskit_windows` and `accesskit_macos` are target-specific. Their absence
  is not a meaningful Linux hello-build test. The Linux
  `accesskit_atspi_common` and `accesskit_unix` patches must be paired for
  table-cell accessibility and other adapter behavior.
- `wgpu-hal` and `naga` carry GPU/runtime and shader-validation fixes;
  `parley_engine` carries text shaping/correctness fixes. A compiler-only
  test does not detect those regressions.

See the exact rationale and list in
[upstream Cargo.toml](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/Cargo.toml)
and the [pin checker](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/scripts/check_rune_pins.py),
which rejects a missing or extra patch even if a specific platform can build.
Do not silently omit patches or mix sources to get a quick compile.

Recommended GUI structure: an excluded standalone GUI Cargo workspace with its
own lockfile and patches, path-depending on the shared, UI-independent Rust
application/protocol crates. This isolates the large GUI/toolkit dependency graph
from routine core/CLI builds while still sharing the authoritative typed
actions. Keep the patch list and Git revision auditable; run the pin checker
against the selected upstream manifest and resolved GUI lockfile. Do not use a
local temporary Rune clone as a committed dependency.

## Feasibility proof sequence

| Proof | Rune affordances | Application work / acceptance evidence |
| --- | --- | --- |
| Native hello and build | `App`, keyed element tree; headless PNG, element tree, scripted input | Build pinned GUI on Linux; launch visible window; run a scripted input, assert state changes, inspect actual screenshot. Record Rust compiler, dependency pin, renderer and native environment. |
| NPC author and player preview | Rune-kit fields, buttons, list, accessibility; independent `WindowSpec` | Use the same typed application client as CLI, create fixture campaign, select/edit NPC, reject stale/invalid edit, save/reopen and compare CLI result, show only explicitly allowlisted player projection in a separate window. No database writes or independent validation in UI. Inspect GM/player trees and screenshots, including private-data exclusion. |
| Rich notes | `TextEdit` rich marks, paragraph/heading/list blocks, caret, IME, local undo, HTML clipboard | Preserve existing Plate JSON as canonical storage. Render image/caption/column and unknown node fixtures; edit supported blocks in place while retaining unsupported nodes and attributes. Test text and formatting, cross-block selection/copy/paste, image insertion, columns, undo, IME, and round-trip semantics against fixtures. Do not flatten to plain text or Markdown. |
| Map interactions | `canvas`, GPU vectors/images, clipping, `Live<f32>`, drag handlers, custom compositor | Pin/token hit testing and pan/zoom local to view; drag preview commits one semantic action via core; verify accepted state and undo with actual CLI journey. Render square/hex grids, token/pin layers, fog and safe player projection. Use representative large image and test memory/frame responsiveness with pan/zoom and many tokens. Pixel/gesture tests must distinguish visual preview from committed state. |
| Persistent workspace | Rune-kit recursive `SplitPane` and `TabStrip` support pointer/keyboard resizing, reorder/tear-out | Own semantic pane tree, stable tab/view identities, focused pane, drag docking/drop targets, close/reopen and history in application. Test nested horizontal/vertical splits, moving tabs across panes, keyboard focus, back/forward, save/reopen layout and screenshots. A single sidebar and two tabs is not Dockview parity. |
| Native presentation and platform | independent typed windows, monitor enumeration, placement, fullscreen, lifecycle, file dialogs, accessibility | Two-window GM/player live interaction; explicit screen targeting; Live/Next, Pause/Resume/Stop and checkpoint restore; closing player stops publication; GM navigation never changes player screen. Inspect public-only tree/frame, test hidden objects and monitor disconnection, native dialogs and real platform accessibility. Run on each agreed release OS before cutover. |

See [Rune sketch example](https://github.com/anomalyco/rune/tree/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/examples/sketch),
[live values](https://github.com/anomalyco/rune/tree/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/examples/live-values),
[rich editor](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-kit/examples/rich_editor.rs)
and [rich text model](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-edit/src/model.rs).
The rich text model is a string with inline byte-range marks and one block
per line; it cannot by itself faithfully represent arbitrarily nested Plate
documents. A compatibility adapter or purpose-built editor is a significant
implementation cost. Unsupported node editing must be explicit and lossless.

The [split-pane implementation](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-kit/src/shell/split_pane.rs)
explicitly supports recursive binary split trees; [tab-strip](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-kit/src/shell/tab_strip.rs)
offers reorder/tear-out events, not a complete application docking model.

## Player window and Linux caveats

Use `rune::open_window(WindowSpec<PlayerState>)` via the existing GUI event
loop. The independent window has separate typed state and should receive only
the already-built player-safe projection, not a shared GM state with visual
hiding rules. Forward explicit close/stop events to the presenter controller;
closing the GM window must also close any independent player window because
Rune keeps the process alive until its last independent window closes.

See [independent window API](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/spec/erased.rs),
[display enumeration](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/displays.rs),
[display geometry](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/spec/display.rs)
and [window placement](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/handle.rs).
`rune::displays()` provides name, identity, bounds, scale and primary-monitor
status; the initial `run_windows` factory also receives displays.
`WindowHandle::place` targets a display, while absolute
`set_position` and `set_logical_position` explicitly do not support Wayland.
Do not promise forced projector placement on Wayland until a real compositor
test proves an adequate route. Test negative monitor origins, mixed DPI,
hotplug, fullscreen/close and safe fallback.

**Observed in the current Linux execution shell:** runtime libraries
`libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, `libwayland-client.so.0` and
`libvulkan.so.1` are present. No `DISPLAY` or `WAYLAND_DISPLAY` variable was
set and `Xvfb` was not found on PATH. This is not proof that a separately
managed cloud desktop is unavailable; connect to the intended desktop before
the native-window check. A Vulkan loader is not itself a GPU/ICD check.
Upstream documents CPU fallback for visible windows without Vulkan and
display-independent headless snapshots. Neither has been exercised yet in
this project. Native file dialogs require Rune's optional
`native-file-dialog` feature and working OS dialog integration.

## Verification and release boundary

Record exact commands, exit statuses, focused tests, and visual artifacts per
proof. Example commands **once the GUI target exists**:

```sh
cargo build --manifest-path <gui>/Cargo.toml --locked
cargo test --manifest-path <gui>/Cargo.toml --locked
<gui-binary> --snap /tmp/campaign-native.png --size 1280x800
<gui-binary> --tree /tmp/campaign-native-tree.json --settle
<gui-binary> --script <fixture-input-script> --frames 24 --every 3 --strip /tmp/campaign-native-strip.png
<gui-binary> --window player --snap /tmp/campaign-player.png
```

Use disposable synthetic campaigns, never the GM's original files. Exercise
both real Rust backend journeys and actual Rune input/rendering; record real
OS interactions and screenshots as separate evidence. The headless harness
uses a virtual clock and cannot establish real multi-monitor behavior.

Rune includes its own headless tooling in debug builds; release builds only
opt in with `tooling`. Do not enable that feature in distributed builds.
The application diagnostics CLI remains a separate development-only,
default-off feature/target and must not expose diagnostics or injected
failures in distributed executables. Verify both release and development
feature builds instead of assuming the default feature boundary is enough.

If a feasibility gate fails, preserve the headless migration and identify
the blocker, its impact on parity, and a proposed resolution. Do not weaken
rich-note, docking, map or projector requirements silently. Review supported
OS/release targets and any substantial editor strategy changes with the owner
before declaring parity. Puzzles remain subject to their separate plugin
architecture decision.

## First bounded proof results

The isolated [campaign-native workspace](../apps/campaign-native/README.md)
now uses the exact candidate revision and a dedicated `campaign serve`
JSON-RPC child host. A real synthetic GM interaction selects an NPC, edits its
public description and publishes an independent, public-only snapshot window.
This is evidence for the **first NPC author/player preview** feasibility slice,
not completion of the other table rows.

Observed checks in Debian 13 / Rust 1.100.1:

| Check | Result |
| --- | --- |
| `cargo fetch --manifest-path apps/campaign-native/Cargo.toml` | Exit 0. Committed lockfile resolves the pinned upstream Git source. |
| Upstream `check_rune_pins.py` against the GUI manifest and lockfile | Exit 0: Rune pins agree. |
| `cargo build --manifest-path apps/campaign-native/Cargo.toml --locked` | Exit 0 after correcting a toolkit typography token. |
| `cargo test --manifest-path apps/campaign-native/Cargo.toml --locked` | Exit 0: 3 passing tests, including real CLI projection/revision checks, strict player DTO decoding and a Rune runtime click. |
| `cargo clippy --manifest-path apps/campaign-native/Cargo.toml --locked --all-targets -- -D warnings` | Exit 0. |
| Rune initial GM snapshot and accessibility tree | Exit 0 after providing a software Vulkan ICD; shows Mira and a synthetic GM-only marker. |
| Rune scripted GM select, type, apply and open-player; separate GM/player captures | Exit 0 for both captures. The player tree shows Ivo Reed / “A ferryman carrying a green lantern.” and no private fixture marker. The GM tree still contains the synthetic GM-only note. |
| Shared virtual Linux desktop native interaction | Observed selected Ivo Reed, keyboard-edited public description to `moonlit harbor`, verified draft did not change preview until Apply, opened a separate native player window showing exactly the committed card and no GM notes, closed it via system window close with GM window still active, then closed GM. Rune used CPU rendering fallback; physical monitor selection remains untested. |
| Isolated real X11 native window and input via Xvfb | Exit 0: 1100×680 GM and 720×520 player windows become viewable, a native click/keyboard edit publishes “A ferryman carrying a blue lantern.”, and a native Close button removes the player window. The independently captured [actual player screenshot](../apps/campaign-native/evidence/x11-player-edited.png) was visually inspected. |

The initial screenshot attempt reported no suitable graphics adapter because
the Debian environment had the Vulkan loader but no installed ICD. For the
successful retry, the distro-matching Mesa package
`mesa-vulkan-drivers_25.0.7-2+deb13u1_amd64.deb` was extracted into a temporary
directory and its `libvulkan_lvp.so` ICD selected through `VK_ICD_FILENAMES`
and `VK_DRIVER_FILES`. No system packages or original campaigns were
modified. Xvfb/xdotool were similarly extracted for the isolated X11 proof.
This establishes native input/windowing on a virtual X11 display, **not**
physical monitor selection, fullscreen behavior or multi-OS parity.

The reproducible [headless check](../apps/campaign-native/scripts/verify-headless.sh)
asserts the exact player accessibility tree and private-data exclusion, not
just successful screenshot generation. Static captured examples:
[GM](../apps/campaign-native/evidence/gm-edited.png) and
[player](../apps/campaign-native/evidence/player-edited.png).

Known next steps remain asynchronous typed host integration, actual campaign
open/save, the core presenter lifecycle, native portrait rendering, rich
notes, maps, persistent docking and real multi-monitor testing. The proof
uses synchronous local I/O, and Rune emitted a debug startup-blocking warning;
this is a measured limitation, not the intended production request model.

## Real campaign lifecycle and persisted Presenter increment

The initial fixture-only app has become an incremental campaign application.
Normal builds start with no campaign open. New, Open and Save use typed
JSON-RPC and the real package lifecycle; NPC creation and description edits
use the same working campaign. Separate path inputs distinguish the first
save destination from the Open target. A dirty switch or normal GM close
requires explicit Save, Discard or Cancel; a failed open leaves the previous
campaign and editor draft intact. File pickers and richer native authoring
remain deferred.

The GM Presenter panel uses the persisted `presentation.status`,
`presentation.stage`, Play, Pause, Resume, Discard, Stop and New operations
rather than a local snapshot state machine. Campaign save refreshes the
checkpoint through the core. The GM displays exactly one preview, with an
explicit Live/Next toggle (Next becomes the default on Pause, Live on
Resume/Stop); changing the preview is GM-local and does not publish.
The independent typed player window accepts
only `presentation.live` frames; the GUI never sends the GM status,
selectors, campaign or NPC records into it. Player OS close dispatches the
same Stop action as the GM button. Control-only metadata decoding permits
safe Stop, normal GM exit and an explicit reset even when a future frame is
unsupported; unknown frames are not rendered or forwarded.

Synthetic auto-seeding is now excluded from ordinary builds. A default-off
`development-fixture` feature requires an explicit new
`CAMPAIGN_DEVELOPMENT_FIXTURE_PATH`; an existing path is rejected. It is not
part of distributed builds.

Observed verification in this increment:

- `cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
  --features development-fixture`, default and all-feature `cargo test`
  (7 passing tests each), and `cargo clippy --all-targets --all-features
  -- -D warnings` exited 0. The full headless verifier exited 0.
- Default GUI screenshot/tree shows no campaign, and a default build has no
  synthetic marker or fixture creation even when the fixture environment
  variable is set.
- The reproducible
  [headless verifier](../apps/campaign-native/scripts/verify-headless.sh)
  creates temporary packages and drives real pointer/keyboard interactions.
  Its ordinary lifecycle script creates a named campaign and NPC, edits and
  first-saves it, encounters a dirty Open confirmation, cancels to retain the
  draft, saves it, creates another campaign, explicitly discards the latter
  and reopens the first. Assertions inspect the reopened name, NPC, saved
  description and absence of dirty state.
- Presenter script stages saved Ivo, Plays, Pauses, edits and Saves. Its
  default Next preview shows the new description; toggling the GM preview
  to Live separately shows the held description. Both GM trees contain
  exactly one preview card, and the independent player tree still holds
  the old description. Discard Next restores the held description; re-stage
  and Resume publish the saved new description. A scripted player close
  request returns the GM to Stopped, New resets the checkpoint to blank,
  and explicit Play/Stop controls operate on that blank checkpoint.
  A separate ordinary Open/Play of the saved paused package restores its
  held Live. Every asserted player tree excludes private fixture markers.
- Actual native X11 isolated-window input additionally selected and staged
  Ivo, opened the player, paused, typed “A ferryman carrying a blue lantern.”
  and saved. Native screenshots confirmed the held player and changed Next;
  the explicit View Live toggle presented only the held Live to the GM.
  Resume updated the separate native player; a standard
  `WM_DELETE_WINDOW` message (not forced window destruction) caused the
  GM's stopped checkpoint. Closing the GM and reopening the package via
  a separate real CLI verified `status == stopped`, the saved Live
  description, and a null `presentation.live`. The same safe Stop path
  is exercised by the GM button and OS close.
- The test-only unsupported-frame protocol fixture verifies that opaque
  future content cannot be decoded as a player frame, while control metadata
  permits revision- and campaign-guarded Stop / exit / explicit reset.

Captured examples:
[empty startup](../apps/campaign-native/evidence/lifecycle-default.png),
[dirty switch](../apps/campaign-native/evidence/lifecycle-pending.png),
[reopened campaign](../apps/campaign-native/evidence/lifecycle-reopened.png),
[paused GM inspecting Next](../apps/campaign-native/evidence/presenter-paused-gm.png),
[paused GM inspecting Live](../apps/campaign-native/evidence/presenter-paused-live-gm.png),
[held player](../apps/campaign-native/evidence/presenter-paused-player.png),
[resumed player](../apps/campaign-native/evidence/presenter-resumed-player.png),
and [actual X11 stopped GM](../apps/campaign-native/evidence/presenter-x11-closed-gm.png).

This proves package lifecycle and NPC/blank Presenter integration, including
actual native independent windows, not full GUI parity. Other known
location/faction/inventory checkpoint types have text-only renderers; native
asset rendering, staging those content types, maps/presence, rich notes,
persistent docked workspace, asynchronous IPC/recovery and physical
monitor targeting remain distinct milestones. Rune's measured debug
main-thread blocking warnings on synchronous save/presentation requests
are retained as a production limitation.

## Native GM workspace increment

The native GUI now uses typed `workspace.status` / `workspace.apply` from
the standalone core. The accepted semantic tree, tab/pane IDs, layout names,
focus, history and checkpoint state originate in the backend; the frontend
does not serialize or overwrite a complete layout snapshot. Rune-kit
`TabStrip` renders semantic tabs and supplies actual reorder/selection/close
gestures. Recursive `SplitPane` instances render the accepted horizontal or
vertical tree. Divider moves provide local visual feedback and coalesce
a burst into an idle-delayed semantic Resize (150 ms); pending resize is
flushed before another workspace mutation/save/switch/exit. A saved package
checkpoints these actions independently of dirty authoring edits.

The initial native layout manager offers create/save/save-as/rename/switch,
explicit save/discard/keep-editing choices for dirty switches, and
confirmation before replacing/reverting/deleting a named layout. Explicit
split/move controls supplement the tab strip. Focus derives from the backend
returned active tab; only that NPC has an editable description, while
background panes show read-only record summaries. A local dirty description
rejects focus-changing workspace actions before submission. Ordinary GM
navigation never stages or publishes anything and does not query or mutate
Presenter state.

Evidence:
- Default and fixture GUI builds, default and all-feature tests (8 passed
  each), and Clippy with all targets/features and warnings denied exited 0.
  Both the new workspace verifier and the existing lifecycle/Presenter
  headless verifier exited 0.
- Backend-integrated application tests assert that a local draft and
  workspace revision survive rejected focus, Back/Forward restore the
  intended characters, Presenter Live and presentation revision are
  unchanged, and an independently reopened package retains the named split,
  ratio and focus.
- The native [workspace verifier](../apps/campaign-native/scripts/verify-workspace.sh)
  drives tabs, divider drag, Back/Forward, dirty draft rejection, close/reopen,
  named layout save/switch confirmation and sidebar hiding. Its independent
  CLI readback verifies persisted split geometry and layout/focus/sidebar
  state; a fresh ordinary GUI Open renders the same arrangement, with the
  player window still stopped. A separate player capture stays on the
  originally staged Ivo while the GM focuses Mira and switches layouts.
- Actual isolated X11 pointer input selected Ivo, made a split, dragged its
  divider and focused Mira. The resulting
  [native screenshot](../apps/campaign-native/evidence/workspace-x11-split.png)
  was inspected, then a standard OS close and separate CLI reopen verified
  the horizontal split ratio `0.6071428656578064`, focused pane and persisted
  checkpoint.
- TabStrip drag reorder was independently observed in the persisted package:
  stable tab order changed from `[3,4,5]` to `[4,5,3]`.

Additional captures:
[guarded draft](../apps/campaign-native/evidence/workspace-draft-guard.png),
[named layout choice](../apps/campaign-native/evidence/workspace-layout-confirmation.png),
[vertical workspace with independent live Presenter](../apps/campaign-native/evidence/workspace-final.png),
and [fresh reopen](../apps/campaign-native/evidence/workspace-restored.png).

This is a functional initial workspace slice, not full documented UX parity.
The compact searchable topbar layout switcher, platform shortcuts, tab
drag-to-edge/center cross-pane docking, sidebar divider resize, rendering
stored scroll/camera positions, distinct editable drafts per pane, full
record editors and separate Presenter-mode workspace remain future work.
Explicit split and move actions currently cover actual pane tree mutations;
background panes are read-only until focused. Ordinary workspace commands
remain synchronous host RPC; coalesced resize reduces pointer-loop writes,
but production async transport/disconnection recovery are still needed.


## Native map / redacted Presenter increment

The GM opens the actual Maps directory and semantic map tabs. Typed
`map.list`, `map.get`, and `token.list` responses drive the focused map.
The accepted raster dimensions and token revision are checked; inline
PNG/JPEG/WebP and bounded, hash-checked package asset references decode to
Rune Pixels, rejecting animation and nonidentity orientation as the host does. GM normalized anchor geometry is shared with pointer/zoom/pan,
but does not enter the public renderer. Camera fit/zoom/pan changes checkpoint
through typed `workspace.apply(setPosition)`, coalesced over 150 ms and flushed
before save, tab/layout navigation or ordinary exit.

A token drag produces a local ghost then calls `token.previewMove`; only a
matching accepted revision and path installs a verified endpoint. Confirm
consumes the proposal exactly once and calls `token.move`; preview/cancel never
changes a record. The bounded initial authoring controls expose half-map
reveal/conceal and selected-marker visibility with optional independent public
labels. There is no full fog brush or overlay/creation/editing UI in this slice.

Map staging selects saved content only. A strict map DTO accepts title, raster
dimensions, inline redacted WebP URL and normalized allowlisted public markers,
without GM IDs or private labels. PlayerWindow receives only an independent
validated `presentation.live` frame; it decodes its own public raster cache,
with no package path or original-artwork fallback. The shared campaign-media
checkpoint validator requires opaque, clean lossless WebP without ancillary
metadata, and dimensions must match. Then a second bounded decode obtains
Rune pixels (allocation deduplication remains future transport work). GM Live and Next previews
use the same public rendering but independent caches. Unknown frames and
invalid public raster/marker data fail closed.

Evidence:
- Native tests include normalized geometry, real Rune pointer/pinch events,
  stale/canceled drag rejection, strict public data decoding and typed real
  host token movement history. The preview is read-only and one confirmed
  move adds a single undoable host revision.
- The [headless map verifier](../apps/campaign-native/scripts/verify-map.py)
  creates independent synthetic packages through the actual CLI, importing
  a generated 400×300 raster. It drives Maps navigation, real pointer drag,
  Confirm, save, fog reveal, Pause/Resume and camera zoom. Independent CLI
  readback verifies the persisted token position (0.4, 0.498148…), unchanged
  second token, and camera zoom 1.25, restored by an ordinary new GUI process. A focused
unit test verifies rejected optimistic camera persistence reverts to the accepted
value and an absent camera checkpoint resets to fit. Before Confirm, the saved coordinate
  remains (0.25, 0.35). The paused Live checkpoint retains the old map and
  marker while Next updates; reopening never resumes presentation.
- The rendered player screenshot and separately decoded persisted WebP show
  the right-hand canary region dark while held, then magenta after Resume.
  The held public marker list contains only Scout; after Resume the explicitly
  public revealed far marker appears. GM title, token source and private pin
  labels/IDs are absent from the player tree. Actual isolated native X11
  pointer input reproduced the same preview, confirmation, saved movement,
  fog publication and camera checkpoint.
- [Native verified preview](../apps/campaign-native/evidence/map-x11-preview.png),
  [held player map](../apps/campaign-native/evidence/map-x11-held-player.png),
  [resumed player map](../apps/campaign-native/evidence/map-x11-resumed-player.png),
  [paused Next](../apps/campaign-native/evidence/map-next-gm.png), and
  [camera checkpoint](../apps/campaign-native/evidence/map-camera-gm.png).

This increment is not full map authoring/presentation parity. Creating/importing
maps from native UI, arbitrary fog brush and GM fog overlay, grid/calibration,
editable pins/party, token placement, map links and presentation modes remain
separate work. Map projection RPC and image decode currently block the native
main thread: measured debug software-rendered stage/save/resume calls took
approximately 1.0–1.5 seconds. The next transport slice must move blocking
host work and decode to a worker with guarded result adoption.


## Native asynchronous transport increment

The native UI no longer starts or waits for the child, issues JSON-RPC, or
decodes map images in Rune's input/render callbacks. The worker owns the
transport, child process, and existing typed semantic operation model;
the UI retains its last acknowledged copy and submits one bounded command
at a time. Rune's wake callback and nonblocking poll adopt the completion.
Campaign/host generation, campaign/workspace/presentation revisions, and
draft identity are captured before dispatch. Authoring and navigation
controls are inert during a pending command; they cannot overwrite draft
text or queue overlapping mutations. GM preview choice remains independent.
The local map viewport is retained on same-map result adoption.

Host request/response frames are bounded (16 MiB / 128 MiB including newline).
Pipe write and response receive have a 30-second deadline; graceful shutdown
has a bounded two-second wait and child-specific termination. The deadline
does not cover arbitrary synchronous CPU serialization/deserialization
time; transport sizes do not cap all decoded memory. A malformed envelope,
EOF, timeout, or mismatched identifier after dispatch is an uncertain outcome:
no retry, player output cleared, worker admission closed, retained local
state and explicit reopen/reconciliation. Structured host rejections preserve
error code/action/revisions and published-but-not-adopted path; the latter can
be copied to the Open field without silently discarding the unsaved draft.
A valid but unsupported mutation acknowledgment blocks further mutations until
an explicit read-only refresh; it is not replayed. An accepted Save or other
typed mutation updates the worker model before its follow-up refresh, so a
failed refresh cannot undo or conceal the acknowledgement.

Stop remains available while another operation is pending. It clears/closes
native player output immediately and becomes sticky. The worker result may
still update authoritative GM metadata, but never publishes a late Live
frame after local Stop. The next command is the revision/campaign-guarded
Stop; unsupported campaign switch acknowledgment reconciles identity from
the owned host before Stop. Closing a player window uses the same route;
normal GM exit remains guarded by draft confirmation and waits for an
acknowledged Stop. A failed Stop remains locally blank until explicit
resolution, rather than reviving the previous frame.

Evidence:
- Default and all-feature native tests (29 passed each), strict all-target
  Clippy and native builds exited 0; the tests include bounded real-child
  transport framing/timeouts/shutdown, stale semantic guards, and structured
  published-path preservation.
- The [synthetic worker verifier](../apps/campaign-native/scripts/verify-worker.py)
  forwards each request once to the real CLI. It delays Play responses and
  demonstrates independent GM preview toggling while pending, then sticky Stop.
  It drops a Save response and an independent refresh response after an
  acknowledged Save; both clear output and never retry. Independent CLI
  reopen verifies the saved description and the acknowledged Save remains
  represented in GM state despite failed follow-up refresh. It also forwards
  an actual campaign switch once, deliberately substitutes an unsupported
  acknowledgment, requests sticky Stop, and verifies authoritative identity
  reconciliation plus explicit read-only Refresh without repeating Open.
- Actual isolated X11 pointer and keyboard input held the real Save
  acknowledgement for two seconds while an actual native player window was
  visible. Pressing Stop closed that OS window before Save acknowledgement;
  proxy logs confirmed exactly one Save, then one persisted Stop, no late
  player window, and independent CLI readback confirmed the new description.
- [Delayed Play GM](../apps/campaign-native/evidence/worker-delayed-play-gm.png),
  [X11 immediate local Stop](../apps/campaign-native/evidence/worker-x11-immediate-stop.png),
  [X11 authoritative Stop](../apps/campaign-native/evidence/worker-x11-stopped.png),
  [accepted Save / uncertain refresh](../apps/campaign-native/evidence/worker-uncertain-refresh.png).

This removes the earlier synchronous RPC/decode limitation for existing native
workflows; it does not assert full production performance or automatic crash
recovery. Large snapshot cloning/decoded memory, request-level progress and
cancellation, platform packaging/physical monitors and reopen UX remain
future work.

## Location, faction and inventory editing

The native GM workspace opens real, persisted location and faction destinations
and the shared inventory. UI-owned drafts produce immutable candidates for typed
host updates. Exact normalized acknowledgements, identity/revision checks, and
recovery guards prevent a delayed or malformed response from silently discarding
local edits. Global Save applies the focused valid draft before writing; explicit
Apply is a campaign edit. Failed Open, including a switch attempted after an
explicit Discard choice, retains the current draft until an accepted replacement.
Archived records are excluded from active lists and new parent choices; retained
historical names are not erased.

The [scripted Rune verifier](../apps/campaign-native/scripts/verify-dossiers-inventory.py)
passed against a stable base-compatible real host; fresh CLI readback confirms
the two revised dossier descriptions and gold 75, unchanged private GM notes,
associations and inventory entries, a restored inventory destination on ordinary
reopen, and a public-only inventory frame including category and note.
The native test suite passed 43 tests and strict Clippy/build; independent review
and screenshot inspection passed.

- [Dirty navigation guard](../apps/campaign-native/evidence/dossier-dirty-guard.png)
- [Rejected switch retains draft](../apps/campaign-native/evidence/dossier-rejected-switch.png)
- [Restored inventory destination](../apps/campaign-native/evidence/dossier-restored-inventory.png)
- [Player-safe inventory](../apps/campaign-native/evidence/dossier-saved-player.png)

This is the first integrated general record editor slice, not full dossier
parity: link authoring, image import, archive/restore controls, faction charts,
full rich-text editing, and other record editors remain separate increments.

## Native NPC notes, sessions and story threads

The GM workspace now opens persisted Session and Story thread directories and
record tabs, with explicit creation. The NPC public-description and private
note-leaf changes form one typed update; an accepted semantic edit is one
undoable history step. Existing Plate text leaves retain their original marks
and unknown JSON nodes, including unsupported widget placeholders. Session
metadata, four private note documents, and existing beat status/order are
editable; historical visits, planned places and links remain preserved.
Story thread metadata and existing rich-note leaves remain GM-only.
Drafts remain UI-owned, and guarded acknowledgements, detached recovery,
failed switches, and late-input exit protection apply to all three editors.

The [real-host scripted verifier](../apps/campaign-native/scripts/verify-story-editors.py)
passed against a stable v17 real CLI host. Exact request logs verify one
NPC update for combined public/private edits and one session/thread update
and creation each. Independent fresh CLI readback confirms marks, opaque
nodes, untouched leaves, beat place, historical visit and links survive.
The player frame contains the saved public NPC description only, never
private note content. Native 63-test suite, strict Clippy, fmt and legacy
lint passed; independent review and screenshot inspection passed.

- [Guarded private NPC draft](../apps/campaign-native/evidence/story-npc-draft.png)
- [Saved public NPC output](../apps/campaign-native/evidence/story-saved-player.png)
- [Restored private thread](../apps/campaign-native/evidence/story-restored-thread.png)
- [Restored private session](../apps/campaign-native/evidence/story-restored-session.png)

Existing-leaf editing is intentionally lossless, not full Plate-equivalent
document authoring. Formatting commands, new blocks/images, structural
editing, beat/visit/place authoring, public story cards and richer link
navigation are not established by this increment.


## Native player directory and composition

The existing Presenter panel can stage saved Characters, Locations, Factions
or Inventory explicitly, and switch between one Live/Next preview and a
Composition controls view. The controls prepare only the accepted Next state:
choose a saved active NPC/location/faction spotlight, prepare an ordered
presence strip, explicitly reveal or anonymize an identity, mark speakers,
hide/show the strip, choose its edge placement, and enable/show/dismiss fixed
available-view categories. Saved source choices are identity-only and captured
from an acknowledged clean saved/open campaign; unsaved edits and unsaved
archive/restore do not change them. An unknown catalog after a failed or
unsupported acknowledgement is not treated as an empty/missing catalog;
source-dependent actions are blocked until reconciled, while explicit
dismiss/clear remains available. Every layer action uses the captured campaign
ID and presentation revision, not a silently refreshed guard.

The public player DTO is a closed nonrecursive base plus strict composition
envelope. The independent window receives only the separately fetched
`presentation.live` frame after equality verification against checkpoint
status. Unknown presence has only the fixed Unknown silhouette and speaking
flag. Public card/portrait pixels are prepared on the serial host worker from
embedded PNG/JPEG/WebP only; no filesystem/path/GM lookup or network fetch.
Card image decoding bounds individual bytes/dimensions, aggregate encoded
input (24 MiB), mounted image slots and aggregate decoded pixels (16 million);
WebP physical RIFF framing is checked before metadata/decoder reads. Missing,
unsupported and over-budget card images show a neutral placeholder. Redacted
map validation remains independent and stricter. A malformed public frame
clears output; a missing card image never falls back to private artwork.

The real-host [composition verifier](../apps/campaign-native/scripts/verify-presenter-layers.py)
opens fresh disposable packages and exercises actual Rune interactions,
Pause/Next, Resume, host-clock expiry and Stop. Native X11 proof with actual
pointer input across distinct GM/player windows confirms the held player pixels
are identical before and after staging a different base and dismissing the
spotlight in Next. Resume publishes inventory, its fresh cue expires, Stop
closes the player window, and an independent fresh CLI open confirms persisted
equal Live/Next, no remaining hint/spotlight and no active output. Private
identity IDs/notes are absent from player trees. The scripted verifier additionally changes the anonymous speaker to quiet in
Next and verifies the held Live remains speaking, then verifies a delayed
composition acknowledgement is followed by exactly one authoritative Stop.
Default and all-feature native tests passed 74/74, strict Clippy/build/fmt,
legacy lint and diff checks passed, and independent review/readback approved.
The worker's sticky Stop suppresses late composition acknowledgements; the expiry tick is deferred
while busy or blocked by recovery, and failed or inconsistent due ticks are
not automatically retried. The cue currently disappears on committed tick
rather than an animated fade. This does not establish physical projector
placement, separate Presenter tabs/framing, full directory virtualization or
large-campaign performance parity.

- [Actual X11 saved-source controls](../apps/campaign-native/evidence/presenter-layers-x11-controls.png)
- [Actual X11 exact held composition](../apps/campaign-native/evidence/presenter-layers-x11-held.png)
- [Actual X11 GM Next preview](../apps/campaign-native/evidence/presenter-layers-x11-next.png)
- [Actual X11 resumed composition](../apps/campaign-native/evidence/presenter-layers-x11-resumed.png)
- [Actual X11 expired cue](../apps/campaign-native/evidence/presenter-layers-x11-expired.png)
- [Actual X11 Stop](../apps/campaign-native/evidence/presenter-layers-x11-stopped.png)

## Native item catalog and custom properties

The native GM item catalog uses the typed active item list, with a name-pinned
scrollable table, explicit search, typed property sorting, column visibility,
selection and tab-scoped horizontal/vertical positions. New items open an
editor beside the catalog where the existing layout permits it. Text, number,
checkbox and ordered choice fields preserve unset versus zero/false/empty
values; staged new definitions and item values commit as a single guarded
host mutation. Local draft protection, exact compound acknowledgements,
undo/redo and Save/reopen use the same editor/worker lifecycle.
Archived records remain absent from the active catalog. No catalog action
awards an inventory item or publishes a player card.

Actual Rune interaction and independent CLI reopen verified typed custom
values and definitions, created item, retained private notes, selection and
catalog preferences. Horizontal scroll shifted property cells by 230 pixels
while the Name column remained pinned, and vertical scroll by 150 pixels;
fresh reopen restored both exactly. The native suite passed 83 tests,
strict Clippy/fmt and legacy lint; independent review passed.

- [Item editor](../apps/campaign-native/evidence/item-detail.png)
- [Saved catalog](../apps/campaign-native/evidence/item-catalog-saved.png)
- [Fresh catalog reopen](../apps/campaign-native/evidence/item-catalog-reopen.png)
- [Pinned Name during horizontal scroll](../apps/campaign-native/evidence/item-catalog-horizontal.png)
- [Restored catalog scroll](../apps/campaign-native/evidence/item-catalog-scroll-restored.png)

Artwork import, archive/restore UI, legacy catalog position import, advanced
table operations and independent per-tab dirty drafts remain follow-ups.

### Native record search and archive-first lifecycle

The native workspace now opens the persisted v19 Search and Archive
directories. Search submits bounded explicit name/title/location-ancestry
queries with kind and Active/Archived/All filters; page and result events are
revision- and campaign-bound and open exact kind/ID destinations through the
normal semantic workspace action. Query text and results are local, not
campaign authoring. All nine record kinds are addressable, including separate
creature definition and creature instance identities.

The focused record has host-validated Active/Archived status and a primary
Archive action (or Restore). The permanent deletion control first obtains
the host's impact preview; Cancel sends no deletion and only a second explicit
confirmation for the same exact kind/ID and revision can submit deletion.
Recorded history and existing backups may retain a permanently removed
record. Working changes require Save; no lifecycle/search action stages
Presenter output. Archived and unavailable records cannot be staged from the
focused record. Search/preview queries do not preflush unrelated workspace
preferences or update campaign history.

The native UI's serial host worker accepts and reconciles the mutation
acknowledgement before enabling further work. It independently verifies the
campaign identity, package path, revision, dirty flag, and exact record status
of the following snapshot. A mismatch requires explicit reconciliation rather
than replay. Pending edits block navigation/lifecycle actions; map marker label
drafts have an explicit discard control. Archived maps do not mount the
editable map canvas. Archived records and currently non-editable creature
catalog records show a bounded, GM-only read-only text summary, omitting
artwork and image URLs, with up to the first twenty references/backlinks per
direction and explicit archived/unavailable historical endpoint status. Full
read-only structured dossier/artwork rendering and paged relationship
navigation/authoring remain separate work.

The synthetic verifier `apps/campaign-native/scripts/verify-record-lifecycle.py`
uses an ordinary native build and the real CLI host, a synthetic-only proxy
recording method names, and fresh independent package readback. It covers
same-name NPC/location discovery, all-scope and kind filters, blocked dirty
navigation/archive, explicit archive/restore, cancel/review/confirmed delete,
archived map and creature-definition destinations, historic creature
provenance, and unchanged player Live/Next.

### Native Presenter tabs, framing and periodic checkpoints

The native Presenter reads v20 tab state with strict private selectors and a
separate closed public viewport DTO. Keeping the staged Next view as a tab,
activating, closing and reordering tabs, and explicitly changing Next's map
center/zoom or card/directory/inventory scroll fraction are guarded host
actions. The native UI checks the acknowledged campaign and revision, tab
association, unchanged playback and exact held Live before adopting a tab
result. Closed tabs do not select another tab implicitly. Map geometry uses
the public raster and markers only, with normalized coordinates and zoom
from 1–16; card and directory scroll uses static clipped content rather
than player-controlled scrolling. Default framing retains the base wire
shape. Pause holds exact Live pixels; Resume publishes Next, and revisiting
a tab restores its retained framing. Native controls here are explicit
buttons, not map-drag/scroll gestures or a new docked Presenter workspace.
The v21 static Scene frame and Scenes hint category are also understood;
the verified clean raster is rendered without GM identity or asset
lookup. Native Scene authoring/library, archive/search/workspace integration
and projector display targeting remain separate work.

The serial host worker issues a compact guarded heartbeat every five seconds
while a valid player projection is active (Live or Pause), when not already
occupied by another host operation. It transfers only the acknowledged
elapsed metadata, not status or image frames, and leaves player pixels,
drafts, tabs, history and semantic revision unchanged. A definite failure
suspends automatic attempts for that guard; an uncertain result clears
output and is not automatically retried. Stop cancels future heartbeat
publication immediately even when an acknowledgement is in flight.

The reproducible synthetic single-virtual-desktop test
`apps/campaign-native/scripts/verify-presenter-tabs-x11.py` uses actual
X11 pointer interaction, separate GM/player windows, a stable v21+ CLI,
real package reopening and a test-only delayed-response proxy. It measured
pixel-identical held frames before/after staged crop, distinct resumed crop,
and pixel-identical restored crop after switching Inventory then back to
Map. The saved tab and public viewport agree in an independent CLI reopen.
An actual Scene render contains only the public title and raster. Stop
removed the player window while a paused heartbeat acknowledgement was
delayed (no late reopening); reopened paused checkpoint was stopped with
elapsed time retained. A separate abrupt native process kill after a
successful compact heartbeat recovered its exact 5,047 ms checkpoint,
without a semantic Stop or status/live refresh in the trace. Tests and
independent review passed; this is not physical monitor/OS fullscreen or
hotplug evidence.

- [Held map](../apps/campaign-native/evidence/presenter-tabs-held.png)
- [Exact held pixels after Next framing](../apps/campaign-native/evidence/presenter-tabs-held-after-next.png)
- [GM staged crop](../apps/campaign-native/evidence/presenter-tabs-next-framed.png)
- [Resumed crop](../apps/campaign-native/evidence/presenter-tabs-resumed-crop.png)
- [Reactivated map tab](../apps/campaign-native/evidence/presenter-tabs-tab-restored-crop.png)
- [Static public Scene](../apps/campaign-native/evidence/presenter-tabs-scene-player.png)
- [Stop before delayed heartbeat acknowledgement](../apps/campaign-native/evidence/presenter-tabs-stop-before-heartbeat-ack.png)
- [Compact heartbeat before abrupt process exit](../apps/campaign-native/evidence/presenter-tabs-heartbeat-before-crash.png)

### Native Scene cue library and explicit authoring

The native app now opens the persisted v22 **Scenes** directory and exact
Scene record destinations. The directory is a bounded, active GM registry
with private name, optional public title and raster dimensions; duplicate
names never substitute for record IDs. Scene records participate in the
existing global Search, archive directory, archive/restore and permanent
deletion review, with an archived read-only summary. Opening a library or
record never stages it.

A new or existing cue has visibly separate private GM name, optional
public title and explicit public artwork file fields. Browse returns only
a guarded candidate path; Prepare reads bounded image bytes on the worker,
calls the core image preparation and clean still-WebP verifier, and
retains the verified exact bytes/dimensions locally. Apply is a distinct
guarded create/update mutation; metadata-only updates retain the exact
accepted image reference. The client verifies the acknowledgement,
campaign/revision/path/registry and independent record readback before
mounting the accepted clean editor. Stale or uncertain results retain
local text for explicit copy/discard, never retry automatically. Apply is
working-only; Save is separate, and a new unsaved Scene cannot be staged.
The Presenter uses accepted saved active Scene identities only.

Actual X11 pointer/keyboard interaction against v22 used two distinct
synthetic image files and separate GM/player windows. Prepare did not
change the campaign revision or create a cue. Apply focused the new
record while leaving Stage disabled until Save. Explicit Stage, retaining
a Presenter tab and Play showed only the public title and artwork. During
Pause, changing both public title and artwork, Apply and Save left the
player screenshot byte-identical; Next showed the replacement and Resume
displayed it. A later private-name-only edit and Save left the resumed
player screenshot byte-identical. Archive appeared read-only and disabled
Stage; the archive and search directories opened the exact Scene by kind
and ID. Independent CLI readback confirmed exact saved Scene, public
projection, private tab selector and persistent Scene/Scenes workspace
destinations. A fresh GUI process reopened with no automatic player
window, and deliberate Play recovered the exact resumed pixels.

The script `apps/campaign-native/scripts/verify-scene-editor.py` also
exercises the real Rune picker event API (scripted answer/cancel), bounded
worker preparation, and CLI readback. X11's physical file-picker portal
was unavailable in this virtual desktop; manual path entry exercised the
same worker and a real desktop picker backend remains a platform gate.
Scene thumbnails/artwork previews inside the authoring form, timed media
beats and physical projector display placement remain separate work.

- [Explicit prepared artwork](../apps/campaign-native/evidence/scene-native-prepared.png)
- [Working cue; Save before staging](../apps/campaign-native/evidence/scene-native-applied-unsaved.png)
- [Held Scene](../apps/campaign-native/evidence/scene-native-held.png)
- [Identical held Scene after replacement Save](../apps/campaign-native/evidence/scene-native-held-after-save.png)
- [Saved replacement in Next](../apps/campaign-native/evidence/scene-native-saved-next.png)
- [Resumed Scene](../apps/campaign-native/evidence/scene-native-resumed.png)
- [Private metadata-only edit](../apps/campaign-native/evidence/scene-native-metadata-saved.png)
- [Archived read-only Scene](../apps/campaign-native/evidence/scene-native-archived.png)
- [Scene in Archive](../apps/campaign-native/evidence/scene-native-archive-library.png)
- [Exact Scene search](../apps/campaign-native/evidence/scene-native-search-results.png)
- [Fresh process reopen](../apps/campaign-native/evidence/scene-native-fresh-reopen.png)
- [Exact restored player Scene](../apps/campaign-native/evidence/scene-native-reopened-player.png)

### Verified native projector output (Linux/X11)

Windowed player preview remains the deliberate default. The Presenter now
offers a session-local output selection while stopped: each usable native
display is identified by its platform identity, name, physical bounds and
scale. Unknown and overlapping/mirrored display targets are unavailable;
a removed or changed selected display is never replaced with the primary
monitor. Output preferences are not persisted in campaign packages.

Explicit projector Play creates an opaque black native window first, with
no public frame payload. A bounded startup handshake observes actual
placement on the selected display, requests fullscreen once, and requires
exact actual fullscreen identity, content bounds, scale and a complete
blank draw at the target size before submitting Play to the serial host
worker. Late acknowledgements cannot revive a revoked output generation.
Placement changes and display notifications are checked during startup
and playback, including while host work is pending. A mismatch clears and
closes output and uses the sticky Stop path; a new explicit selection is
required after target loss. Escape on the projector also Stops. No
automatic windowed fallback is used. Saved public projections remain the
only source of player pixels.

The native policy is tested deterministically with synthetic monitor
inventories, negative origins, duplicate identities, overlapping bounds,
scale changes, invalidation and bounded startup. Actual X11 verification
uses an isolated Xvfb display with xfwm4 supporting EWMH fullscreen, a
delayed real host acknowledgement, native window geometry and screenshots.
This establishes a single-screen Linux/X11 path, not physical hotplug,
mixed-DPI or multi-monitor hardware certification. The compositor may
change or expose desktop contents before delivering a notification;
there is no guarantee about transient desktop pixels outside this app.
Wayland cannot currently certify placement and is deliberately unavailable
for projector output. Windows and macOS platform validation remain open.

- [Explicit monitor selection](../apps/campaign-native/evidence/projector-native-projector-monitor-list.png)
- [Default windowed preview](../apps/campaign-native/evidence/projector-native-local-windowed.png)
- [Blank confirmed fullscreen before Play acknowledgement](../apps/campaign-native/evidence/projector-native-blank-before-play-ack.png)
- [Actual fullscreen public Scene](../apps/campaign-native/evidence/projector-native-verified-fullscreen.png)
- [Fullscreen loss requires deliberate new selection](../apps/campaign-native/evidence/projector-native-fullscreen-lost.png)
- [Blank during delayed Play](../apps/campaign-native/evidence/projector-native-pending-play-blank.png)
- [Stopped after delayed Play acknowledgement and Escape](../apps/campaign-native/evidence/projector-native-delayed-stop-complete.png)
- [Blank before deliberate fullscreen loss during delayed Play](../apps/campaign-native/evidence/projector-native-pending-placement-blank.png)

The real verifier `apps/campaign-native/scripts/verify-projector-x11.py`
checks default windowed geometry and Stop, actual fullscreen geometry and
blank-before-ack, public presentation, fullscreen loss both before and
after delayed Play acknowledgment, Escape while acknowledgment is pending,
exactly one eventual host Stop, and no late/fallback window. Each scenario
independently reopens the synthetic campaign through the CLI and checks a
stopped public checkpoint with no private Scene identity in its frame.
