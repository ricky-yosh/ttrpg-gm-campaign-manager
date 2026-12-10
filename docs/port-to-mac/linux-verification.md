# Cloud verification record — macOS port boundaries

This is a Linux engineering verification record, **not native macOS qualification**. Shared product source is still native Rust/Rune; no original campaign, Tauri source or data format was changed. The staged baseline host derives from the already reviewed Linux `7d31314` candidate; production headless Rust code is unchanged by the port (only test harness changes). The port's default-off debug GUI was rebuilt from the new integrated source. Exact binary pair for the following rendered journeys:

| Binary | SHA-256 |
|---|---|
| Optimized host `campaign` | `3cac43e65328164cf9783c02d667255ae2c66f51b80524637702b61c0d085b14` |
| Default-off debug GUI `campaign-native` | `e0e0503bc61bf7a442d588478fd3ae4849620736d074768ed4ba73943fb0a009` |

Both are retained locally as `/tmp/macos-port-gui-proof/debug-pair/{campaign,campaign-native}`. The evidence paths below are ephemeral cloud paths, not distribution assets or a substitute for an exact native Mac run. All campaigns used in these journeys are synthetic.

## Exact verification

- Root locked all-feature workspace: 332 tests (including 70 public CLI journeys), formatting and strict Clippy passed both the initial pass and final full rerun after the test-only Darwin recovery and canonical-path adaptations. Both the abrupt-host recovery journey and private store retention test directly passed; production storage is unchanged.
- Nested Rune workspace: **699 passed, two opt-in ignored**, all features, with exact host above; strict all-target all-feature Clippy and format passed. Fresh default-off debug GUI built with `--locked --offline --no-default-features`. The focused tests include independent mixed-scale topology, invalid/mirror/unknown topology, placement/blank gating, sleep/lock/inactive ticket cancellation, native ingress and dirty guards, keyboard Save/Close routing, regular/symlink/missing sibling policy, and actual native note hydration. Standalone path and projector policy checks also passed.
- All four Apple Silicon target dependency graphs (headless and GUI, default and all features) resolve under `--target aarch64-apple-darwin --locked --offline` after retrieving the previously missing `rfd 0.17.2`. The locked Mac GUI graph selects `core-graphics 0.23.2`, pinned `accesskit_macos` and native dialog dependencies. Only the Linux Rust target and SDK are available; this is metadata resolution, not Mac compilation.
- **142/142** actual schema contracts: 397 successful CLI results using the baseline optimized host, current canonical alias-safe harness. No production headless changes.
- Portable staging, copy-safety, platform-memory and replay-admission tests and documentation checks are independently reviewed. Native Mach-O, Gatekeeper and AppKit behavior still require a Mac.

## Actual UI and rendered replay evidence

| Journey | Evidence | Scope and result |
|---|---|---|
| Native document ingress | `/tmp/macos-port-gui-proof/ingress-v2` | PASS — Rune debug `open_files` events, cold single absolute Unicode candidate, rejected multiple delivery, explicit Open, accepted unsaved NPC, warm second candidate, guarded Open/Cancel retained first dirty draft. Exactly one Open and NPC create; no Save/New/Save Copy. Fresh host readbacks of both sources unchanged. Final screenshot inspected. This is not AppKit delivery. |
| Bundle sibling host | `/tmp/macos-port-gui-proof/bundle-replay-v2` | PASS — Linux runnable binaries in synthetic case-variant `.APP/Contents/MacOS` layout: ambient override ignored when sibling missing or symlinked; exact regular sibling starts despite invalid ambient override. Rendered status trees and PNGs. Not Mach-O or Finder. |
| Keyboard and shell | `/tmp/macos-port-gui-proof/keyboard-shell` | PASS — actual X11 AT-SPI and input: while Open path focused Ctrl-S sent zero Save; focus moved to exact GM workspace button, Ctrl-S dispatched one successful Save; complete shell-mode, held player and Stop/reopen readback checked. The Mac Command-key variant is reducer-tested, not physical. |
| Accessibility | `/tmp/macos-port-gui-proof/accessibility` | PASS — actual Linux AT-SPI names, focus and disabled state, GM actions, distinct Player public-only accessibility tree and Stop, with actual OS-window screenshots. No Mac AX/VoiceOver claim. |
| Projector | `/tmp/macos-port-projector-atspi-1796922351` | PASS — current semantic AT-SPI verifier replaces stale 1280×900 historical pointer points. Four actual single-display X11 journeys: windowed 720×520; fullscreen 1600×1000 blank before genuine held Play acknowledgement, nonblack afterward, then fullscreen loss and no fallback; Escape during held Play; placement loss while held. Exactly one sent and successful Play and Stop each, all four fresh readbacks stopped and private canaries absent. Three black frames independently inspected (RGB zero) and actual window geometry checked. Report SHA `7f679a8fafb3fee7229f437decd7327190d80ee956c31cad5de3b8257b4bc836`; independent review confirms no action retries. Initial failed verifier at stale Play coordinates preserved at `/tmp/macos-port-gui-proof/projector`, no Play RPC was sent. |
| File lifecycle/pickers | `/tmp/macos-port-picker-retest-v2`, `/tmp/macos-port-picker-retest-v3` | Eleven normal rendered cases passed on the larger actual Rune viewport; two uncertain acknowledgement journeys separately passed on same exact pair. Original small-viewport failure before NPC Edit and subsequent missing-description-field failure before Save preserved; no product failure inferred. Exact Save Copy, occupied/nested rejection, canceled sheet/switch, dirty local draft retention, reopen and source+copy readbacks retained. V3 adds private profiles for all readbacks, bounded subprocesses, named focused cases and fresh evidence destination; six prior normal saved pairs reread under final private profile. Headless dialog replay only, not native sheet behavior. |

All independent reviewer findings were addressed: case-insensitive installed bundle recognition, refusal of symlinked sibling, Core Graphics mirror-set/active check, event-observed rather than zero-transient claim, safe fresh replay evidence destination, actual rendered controls rather than historical coordinates, and correct private test profiles. Fresh-output guard unit checks reject direct or aliased campaign directories, renamed folders containing `campaign.sqlite` (including dangling DB links), and prepopulated output directories. This guard is independent of the previously passing GUI actions; no historical failed result is rewritten.

The original native-parity 133-case registry was fully run on its own exact prior candidate (129 direct pass, four separately corrected retests). The above targeted port evidence is **not** a new run of the entire 133-case registry and is not substituted for the older record. The Linux test/build verification protects the changed boundaries; native physical gates remain in the [acceptance plan](acceptance-plan.md).

## Clean optimized Linux engineering candidate

Exact frozen source `fc52cbe32d76c2d728a55930d25ca36f4c999ccb`, clean detached checkout `/tmp/macos-port-linux-release/source`, separate fresh default-off release build of each workspace through the existing Linux stager. Stage and all build evidence file hashes, modes, exactly two executables and lockfiles independently verified. The release stage contains no debug tool or fixture. All three binary profiles use the same freshly built optimized host:

| Profile | SHA-256 |
|---|---|
| Host `campaign` | `30e1b51ec29c30c2bafe5257c99237204f6b9b17bb61b2ee956ab90274ef546b` |
| Release GUI | `f44accb2cebe22ff21966b71b1437b323ef89c6f9370fd846adb0650aabe936d` |
| Nonshipping debug replay GUI | `e0e0503bc61bf7a442d588478fd3ae4849620736d074768ed4ba73943fb0a009` |
| Nonshipping development-fixture GUI | `7bb0dba9f1afed61789ea227be6c11624ec72c903903ec98a1f9d1860d5ad2da` |

The existing debug replay source at integrated `3b3b12e` has byte-identical native `src`, manifest, lockfile and media crate inputs to frozen `fc52cbe`; only tests, docs and verifiers changed. The fresh dev-fixture build from the frozen checkout is separate; its first orchestration invocation rejected an unsupported wrapper argument before Cargo started, then the separate disk-guarded retry compiled successfully. Both nonshipping binaries remain outside the exact stage.

- `/tmp/macos-port-linux-release/manager`: independently verified six-file optimized Linux stage, matching manifest and exact hashes. `/tmp/macos-port-linux-release/build-evidence` records clean release Cargo terminal artifacts, `fresh:false`, opt 3, no features/debug assertions/test and exact source/lock hashes. The existing stage verifier passed packaged synthetic CLI Save/Close/reopen, actual private X11 launch and exact writer lock, `execve` sibling trace, no fixture activation. No native Mach-O or Finder evidence.
- Exact new optimized host: again **397 actual successful replies / all 142 schemas**. No schema changes.
- Synthetic compact-load benchmark (11 maps, one shared asset): full→compact Open/inspect response **142,757,374→2,127 bytes**; Open wall wire **640.37→79.09 ms**, warm inspect median **1050.95→0.06 ms**; map list **142,756,134→1,341 bytes**, median **461.72→0.04 ms**. One independently seeded open per mode and three warm samples; not a representative Mac or hardware performance budget. Report `/tmp/macos-port-linux-release/loading-benchmark/report.json`.
- Portable workspace-boundary tests (3), Linux stager (15), macOS stager (9), fresh replay path guard (3), registry (10) and summary (17) passed.
- Current registered frozen suite: **138** cases, 108 release, 28 debug-replay, 2 development fixture, retaining all 133 original cases unchanged and adding the five port acceptance journeys. This full registry is in progress on the exact profiles above; no aggregate pass claim until the read-only strict summary has finished. Original per-case evidence will remain immutable, with any corrected retests recorded separately.
