# Puzzle mini-games — runtime and GM-input feasibility research

**Decision brief, not an implementation plan or an approved runtime choice.**
Prepared for owner review after independent research in four areas: browser
runtime/packaging, pinned Rune embedding, game authoring and GM input, and
public/private isolation. Sources inspected December 2026, including the exact
Rune revision used by the native app. No browser engine, plugin dependency,
package install, executable puzzle, or GM input model was selected or added.

## What is already decided

The [owner-approved boundaries](product-readiness/decisions.md#owner-approved-relationship-publication-and-puzzle-boundaries)
remain: original TypeScript/web mini-games, operated by the GM, local projector
read-only, ephemeral runtime, and no direct campaign DB access. Linux is the
first release target; Windows and macOS follow. The native Rune app and Rust
core remain the host application, not a replacement web frontend. The following
are separate questions, not conclusions implied by those boundaries:

1. Which web engine do we run, and who distributes and updates it?
2. Do GMs operate a separate web game window, an in-app texture-based game
   surface, native typed controls, or a hybrid?
3. Are plugins first-party/reviewed packages only, or is an external plugin
   distribution ecosystem a later product requirement? A TypeScript plugin is
   not automatically trusted because it is local; arbitrary external loading
   is **not** part of this proposal.
4. Should timed puzzle gameplay freeze on Presenter Pause, or is the GM's
   game pause a separate action from freezing what the audience sees?

## Evidence from the actual native stack

The pinned [Rune `7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a` README](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/README.md)
and [window implementation](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/window/mod.rs)
provide native windowing, input, GPU UI and platform integration, not a browser
runtime. Its [web target](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/WEB.md)
deploys Rune's own WASM UI in a web page. It is not an HTML/TypeScript host inside
our Linux desktop GUI. Rune's [overlay example](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/examples/overlay/src/main.rs)
shows native UI overlays; that does not imply an embedded foreign webview.

Two other pinned capabilities matter and should not be conflated with webviews:

- [`El::native_surface`](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/el/visuals/image.rs)
  and [`NativeSurface`](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune-media/src/native_surface/mod.rs)
  can receive producer frames and display them in a Rune element. Portable
  byte-frame support and gated native imports exist (Linux Vulkan dmabuf,
  Windows D3D shared textures, macOS CoreVideo/IOSurface). The
  [video-tiles example](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/examples/video-tiles/src/main.rs)
  demonstrates such a producer, not a web engine. [`compose::Compositor`](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/compose.rs)
  supports custom GPU drawing; a browser texture's format, device ownership,
  lifetime and synchronization still need real integration evidence. These
  APIs establish **producer into Rune**, not general Rune window export or
  automatic browser GPU interop.
- [`platform::embed`](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/src/platform/embed.rs)
  supports Rune rendering *into* Apple native view layers or Android native
  windows. It is the opposite direction from embedding an arbitrary webview
  inside Rune, and does not establish a Linux/Windows native child host.

Our existing separate player Rune window, verified X11 placement/blank-first
handshake, sticky Stop and strict public raster rendering give a useful
foundation. They are not proof of browser input, browser sandboxing, or live
video performance. The existing [large-atlas X11 proof](native-large-atlas-x11-proof.md)
shows why frame preparation and transport must be measured rather than assumed.

**Cloud availability observation (not support policy):** Debian packages
Chromium `156.0.8078.79-1~deb13u1` and bubblewrap `0.12.0-1~deb13u1` were present;
`/usr/lib/chromium/chromium` alone occupied about 316 MiB, before its other
runtime resources. `pkg-config` did not find `webkit2gtk-4.1` or `gtk+-3.0` in
this environment. This establishes neither usable browser confinement nor
an installed Linux target's dependency list. No runtime was launched in this
research pass and no insecure fallback is proposed.

## Runtime comparison

| Option | Linux-first feasibility | Later macOS / Windows | GM surface and projector | Distribution and maintenance |
| --- | --- | --- | --- | --- |
| OS webview (e.g. Wry) | WebKitGTK + GTK integration; native child example is X11-only; Wayland needs a GTK container/event-loop approach. Existing Rune host is not GTK. | WKWebView / WebView2 native child integration documented by Wry; still prove actual Rune or separate-window host. | Natural interactive web GM view in separate owned window; native child view may be possible per platform. Public raster capture needs separate supported path and cannot simply be assumed compositable. | Small incremental app payload; platform engine versions/update channels differ; Linux runtime package prerequisites. |
| Distro-managed Chromium, separate interactive window | Installed historical example exists; separate supervised process avoids Rune child-window integration. | Browser installation/discovery and packaging differ; no assumption same engine on all hosts. | Browser UI offers complete TypeScript input, but separate window focus/resize/ownership harder. A separate public renderer still necessary; never mirror GM window. | Low bundled payload but required installed engine version, compatibility matrix, explicit missing-runtime UX, OS package update ownership. |
| Distro-managed Chromium, headless bounded render | Official headless screenshot support makes a discrete-frame proof viable. | Similar conceptual path, later OS confinement and installation proof. | Native typed controls or a separate GM web surface; public frame delivered to Rune as bounded pixels. Browser automation API/version and capture overhead matter. Not a portable zero-copy texture interface; continuous games are unproven. | Reuse maintained runtime, but wrapper compatibility, launch/teardown supervision, isolation and offline asset serving must be validated. |
| Bundled CEF windowless/off-screen renderer | Real off-screen API intended for native embedding; Rust integration, subprocesses, sandbox/runtime requirements, accelerated or CPU frame import remain integration work. | Same browser family/version with platform-specific bundles/signing/helper/rendering. | Strong fit if interactive TypeScript games must be composited in Rune; host must map input/focus/IME/resize and import pixels/texture. Separate public surface remains mandatory. | Highest likely app/runtime footprint and maintenance: browser resources, native dependencies, per-platform releases, security refreshes, notices. |
| Bundled Electron sidecar | Documented off-screen bitmap/shared texture path. | Platform builds available, separate runtime packaging. | Can host full HTML/Canvas game and produce frames; otherwise duplicates the native app's shell. Requires separate GM/public surfaces. | Adds Chromium **and Node/Electron** to a Rust-native application, update/IPC/sandbox obligations. Consider only as a comparison candidate, not a return to a web-based host. |

### Official evidence and working examples

- [Wry 0.58.2 documentation](https://docs.rs/wry/0.58.2/wry/) gives actual
  winit examples, X11 child views, GTK/Wayland alternatives, and platform
  engine/dependency differences. Its [WebViewBuilder](https://docs.rs/wry/0.58.2/wry/struct.WebViewBuilder.html)
  documents native child surface creation. Those examples do not prove a Rune
  integration or a portable off-screen texture API. For Windows,
  [WebView2 Evergreen vs Fixed Version](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/evergreen-vs-fixed-version)
  distinguishes Microsoft-managed shared updates from shipping/servicing a
  fixed runtime; [API overview](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/overview-features-apis)
  includes native composition and preview capture capabilities.
- [Chrome Headless](https://developer.chrome.com/docs/automation-and-testing/headless/)
  and [headless capture reference](https://developer.chrome.com/docs/automation-and-testing/headless-cli)
  document unattended rendering and screenshots; [Chrome developer tooling](https://developer.chrome.com/docs/automation-and-testing)
  shows a maintained automation ecosystem. This is evidence for an explicitly
  rendered frame, not a game-grade texture or safe long-lived automation
  boundary. Direct engine-control protocols add compatibility and exposure
  concerns; the proof would require private owned process communication and
  supported version handling, never a shared browser or network endpoint.
- [CEF general usage](https://chromiumembedded.github.io/cef/general_usage.html)
  documents windowless rendering, host input events, process/message-loop
  integration and shipped runtime assets. [CEF architecture](https://chromiumembedded.github.io/cef/architecture)
  distinguishes Alloy/Chrome runtime modes; choose and verify an off-screen
  supported mode in any actual proof. [Binary distributions](https://cef-builds.spotifycdn.com/index.html)
  and [CEF tutorial](https://chromiumembedded.github.io/cef/tutorial) include
  platform builds/sample clients. [Bevy CEF](https://github.com/not-elm/bevy_cef)
  is a concrete Rust-native analogue, presenting interactive webviews in
  renderer textures and forwarding keyboard/mouse input; the project's
  [installation documentation](https://not-elm.github.io/bevy_cef/installation/)
  illustrates the runtime/helper packaging effort. Bevy is not Rune; do not
  treat this as automatic integration. [Wef](https://github.com/longbridge/wef)
  is another Rust CEF experiment, not production validation for this app.
- [Electron offscreen rendering](https://www.electronjs.org/docs/latest/tutorial/offscreen-rendering/)
  explicitly supports bitmap or shared-texture output. This is a real example
  of the rendering mechanism, but adopting Electron only for puzzles is an
  extra runtime and an architectural choice. [Electron security guidance](https://www.electronjs.org/docs/latest/tutorial/security/)
  and [process sandbox model](https://www.electronjs.org/docs/latest/tutorial/sandbox/)
  explain the privilege boundary and update burden. The CEF equivalent is
  [sandbox setup](https://chromiumembedded.github.io/cef/sandbox_setup.html).

**Inference, not a verdict:** OS webviews are attractive if a separate
interactive GM window and platform-specific runtime are acceptable. System
Chromium with a headless public renderer is attractive for a small, discrete
puzzle proof without shipping an engine. CEF off-screen rendering is the
strongest architectural match for a genuinely integrated, rich interactive
web game surface **if** its dependency/security-update burden and actual
performance are acceptable. Electron is a useful comparator, but expensive
and unlike the intended Rust-native architecture. None is yet selected.

## Authoring and GM input — orthogonal to engine choice

A plugin can use ordinary TypeScript + HTML/CSS/SVG, Canvas 2D, or a game
framework rather than a proprietary game DSL. The official
[Phaser TypeScript/Vite template](https://github.com/phaserjs/template-vite-ts),
[scene lifecycle](https://docs.phaser.io/phaser/concepts/scenes),
[input concepts](https://docs.phaser.io/phaser/concepts/input), and
[runnable examples](https://github.com/phaserjs/examples) illustrate standard web
mini-game authoring, asset loading, scenes, pointer and keyboard interaction.
[Vite production build](https://vite.dev/guide/build) and
[static assets](https://vite.dev/guide/assets.html) provide a build-time path
for reviewed static bundles. A build tool is not a plugin ABI or proof of
runtime isolation; Node is an authoring/build dependency, not necessarily a
runtime dependency. Avoid runtime dependency fetching, external assets and
unreviewed templates or generated bundles in the proof.

| GM interaction choice | Strength | Tradeoff |
| --- | --- | --- |
| Typed native controls | Native accessibility/focus, explicit validated domain actions, easy to keep GM secrets and privileged operations out of game renderer. Good for buttons, choices, hints and discrete board moves. | Puzzle-specific input/layout must be expressible through the typed controls; recreating immersive drag/timing interaction in native widgets can defeat the purpose of TypeScript game authorship. |
| Full web GM game view | Authors implement interactive scenes, pointer/keyboard, animation and game logic once in web tooling. Fastest route to unconstrained interactive puzzle variety. | Must separately authorize and contain the GM web surface; input focus, IME, pointer mapping, accessibility, private vs public views and lifecycle become a larger native host responsibility. |
| Hybrid | Native shell, lifecycle, reveal/reset/Stop and accessible high-level controls; bounded interactive game surface handles plugin-specific gestures. Can retain richer JS input while separating publication authority. | Two UI surfaces and a carefully defined adapter/interaction contract; no assumption low latency or easy keyboard/a11y routing. |

The *public* renderer is independently authored in all three cases. It
receives only explicitly shaped public puzzle state; it never mounts GM
controls, receives a solution, or captures the GM browser window. The
[boardgame.io secret-state model](https://boardgame.io/documentation/secret-state.html)
and [state concepts](https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/concepts.md)
provide useful analogies for filtering visible state from private state, not
an obligation to adopt their networking or turn model. The projector is a
passive pixels-only recipient, not another player client; it returns **no
input**. Do not use visibility styling to hide private data in a public page.

A DOM/SVG puzzle can use semantic controls and keyboard access; specialized
Canvas renderers need a separate accessible interaction/status design (see
[canvas accessibility](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/canvas)).
Dynamic games need explicit lifecycle, focus/blur and pointer cancellation,
resize/high-DPI mapping, reduced-motion alternatives and deterministic
pause/reset. Browser [animation timing](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame)
and [page visibility](https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API)
show why hidden/off-screen execution should not assume a stable frame clock.

## Shared defensive boundaries, independent of runtime selection

These are conservative proposed feasibility-proof constraints and candidate
release gates for owner review, not an approval of a plugin ecosystem or a
claim of a verified sandbox. The no-campaign-DB and read-only projector
boundaries are already confirmed. Network capability and external reviewed
plugin distribution remain product questions; the initial proof is offline
and review-limited. A browser's process model is only one
layer. Same-user process separation, a temporary browser profile or a web
view's own permission UI does not by itself establish a filesystem/DB/network
boundary. Compare the vendor documents on
[Chromium process isolation](https://github.com/chromium/chromium/blob/main/docs/design/sandbox.md),
[WebView2 process model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model)
and [user data folders](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder),
and (as an analogy, not a proposed Tauri dependency)
[Tauri capability boundary](https://v2.tauri.app/security/capabilities/).

- Only reviewed, immutable build artifacts and locally packaged assets in the
  feasibility proof; no arbitrary unverified plugin execution. Version and
  dependency provenance/hashes recorded; authoring and runtime separate.
- No campaign-core/SQL/database/file-path, GM record payload, host CLI bridge,
  native arbitrary command or user profile access. Use isolated ephemeral
  workers/profiles; reserve a bounded scratch area and no network/service
  capabilities during the proposed offline proof. Verify actual OS confinement and refuse startup when it
  cannot be provided. A private process alone is not a sufficient claim.
- GM controller may hold only the puzzle-specific ephemeral configuration and
  private solution; public renderer gets a per-plugin explicitly reviewed
  data allowlist, never a generic state object with redacted CSS. Rust owns
  permission to adopt/publish output and validates identity, operation order,
  message/frame sizes, raster dimensions and lifecycle. A trusted plugin can
  intentionally encode data in visual content, so public renderer source and
  schema require review, not merely a hash. No public-to-GM input channel.
- The existing player window remains owned by native host. Publication uses
  validated public pixels and fresh session generation; one output owner at a
  time, no screen/window capture of GM content or alternate-monitor fallback.
  Start/Stage/Play/Pause/Resume/Stop remain explicit. Pause holds last accepted
  public frame exactly. Stop first invalidates frame generation and clears or
  closes local player before asynchronous cleanup; late events cannot reopen.
- Bounded frame queues (latest accepted only), CPU/RAM/timer limits, isolated
  runtime lifetime, fail closed on malformed/late output, process crash or
  unavailable confinement. On stop/campaign switch/app close dispose runtime
  and temporary state. Never auto-open a puzzle from saved campaign or recover
  a private running game from campaign backups. No campaign DB writes or
  automatic replay by puzzle execution.
- Document engine update ownership and actual offline install, runtime missing
  and version-mismatch behavior. Distributed runtime and asset dependency
  notices/security servicing are separate from the app's Apache-2.0 license.

## Recommended small comparative feasibility proof (owner approval first)

Do not build the full puzzle system or standardize an SDK yet. Use one small
reviewed TypeScript implementation and a distinct public-only renderer;
compare two narrowly scoped prototypes, with a third only if needed:

1. **Discrete/low-update baseline:** native Rune GM controls + a separately
   owned, bounded headless renderer using an installed Chromium runtime. This
   tests the minimum required TypeScript authoring and read-only output with
   minimal app packaging changes. It is *not* the production runtime decision.
2. **Interactive baseline:** separate native webview or supervised browser GM
   window with the same synthetic game/public-state boundary, comparing native
   high-level shell commands with actual web pointer/keyboard game input. On
   Linux, record X11 vs actual Wayland/GTK requirements; don't hide differences
   with a platform fallback. The public renderer still returns pixels to Rune.
3. **If integrated continuous interaction matters:** windowless CEF proof of
   web frames displayed through Rune `Pixels` or `NativeSurface`, explicit
   pointer/keyboard/focus and resize with the same public isolation. Compare
   cost and actual supported platform configurations against the alternatives.
   A single proof can use a CPU pixel buffer initially and only investigate
   shared GPU textures after correctness; GPU interop is not assumed.

Two synthetic puzzles (no campaign data, no copied game assets):

- **Four Sigils:** a small grid of symbols with deterministic sequence/progress,
  private GM instruction/hint, and explicit GM start/reset/confirm/reveal.
  Exercise keyboard, discrete commands and canary separation.
- **Clockwork Floodgate:** simple drag of colored gears to matching sockets,
  rotation and a timed visual indicator. Exercise pointer release/cancel,
  scaling, keyboard alternative, focus/IME interaction, reduced motion and
  explicit timer pause/reset. The clock/presentation relationship must be made
  visible to the GM and tested instead of inferred from hidden tab visibility.

Start with 960×540 or 1280×720 public viewport; test 1080p and 4K scaling only
as needed. At 30 frames/sec theoretical uncompressed RGBA transfer is roughly
59 MiB/s (960×540), 105 MiB/s (1280×720), 237 MiB/s (1080p), or 949 MiB/s (4K).
These are arithmetic bandwidth figures, not measured throughput or performance
budgets. Discrete action-triggered frames avoid much of this cost; full
interactive games need honest latency/frame pacing/allocations/CPU/GPU/RSS
measurements and a latest-frame policy, ideally without repeated encode/decode
on the UI thread.

Minimum acceptance for each candidate:

- Record exact pinned engine/bundle/version, Linux distro/graphics environment,
  dependency sizes, cold/warm start, first public frame, GM action-to-render
  median/p95 over repeated inputs, actual frame pacing for animation, idle and
  active CPU/RSS, output resolution, Stop/teardown and repeat launch. Record
  overhead from private/public contexts separately. Test real windows and
  actual input/screenshots; an offscreen screenshot alone is not input proof.
- Use synthetic distinct canaries for GM-only solution/hints, unrelated record,
  original campaign path and private media. Assert public payload/schema,
  renderer-visible content/logs and actual pixel output do not contain them;
  no direct campaign capability exists by construction. Inspect the managed
  process isolation and profile cleanup; no offensive or escape tests needed.
- Pause/hold exact pixels while GM stages state, Resume adopts new valid frame,
  delayed/stale completion after Stop never reopens output, runtime crash
  clears output. Actual selected monitor verification; X11 virtual proof does
  not certify physical second monitor or Wayland. Confirm campaign original
  synthetic source/revisions/backup contents unchanged by all puzzle runs.
- Missing/incompatible engine or failed confinement is a clear unavailable
  outcome; no insecure fallback. Close/relaunch cleans ephemeral state, and
  normal campaign workflows work without the optional puzzle runtime. Linux
  first; macOS/Windows tests separate and not claimed from source alone.

## Owner decision requested after reviewing this research

The feasibility work is deliberately not selecting an engine or GM UI:

- Should the first real puzzle feel like a native control panel with a web
  visual renderer, a separate/embedded interactive web game for the GM, or
  a hybrid with native app controls and a web interaction surface?
- Is an optional distro-managed browser dependency acceptable initially, or
  is a consistent bundled browser/runtime a requirement from the beginning?
- Is initial offline, review-limited plugin authoring acceptable, with any
  network capability or external reviewed distribution considered only after
  a separate security/release design? Should
  gameplay Pause differ from audience hold for timed puzzles?

Research recommends approving the small comparative proof rather than locking
in a runtime now. No puzzle architecture implementation has been started;
independent migration milestones continue while these decisions are reviewed.
