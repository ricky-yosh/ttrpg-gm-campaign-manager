# Native Rust migration — cutover readiness

**Decision required: do not retire the legacy app or treat the native candidate as a qualified public release yet.** The native feature source is frozen at `3dc8f06` and the exact current optimized Linux local candidate is built from `43cf2fc`. All work is on `rust/native-migration`; no push or PR has been created. Original campaigns and the React/Tauri behavioral reference are preserved.

## What is verified now

The native replacement has a standalone Rust/Turso core, portable `.campaign` package, typed JSON-RPC and general CLI, default-off development diagnostics, shared bounded image preparation, and pinned Rune GUI. Archive-first record lifecycle preserves historical identities; permanent deletion is explicit and confirmed. Native dossiers and linked records, sessions/notes/visits, exact Location and atlas preparation/navigation, party inventory and typed Item fields, private/public separation, private rich-note preservation and bounded editor operations, named GM layouts/tabs/docking/history/position persistence, and independent Presenter/player Live/Next/Pause/Resume/Stop/checkpoint behavior have extensive exact synthetic CLI and actual private Linux X11 evidence. The detailed [requirements-to-tests checklist](rust-migration-checklist.md) is the source of truth for scope, not this summary.

- Root: **299** all-feature tests including 64 public CLI journeys; **257** default tests on unchanged core; format and strict Clippy pass. Native: **440** tests in each default/all-feature configuration, one separate opt-in real-host proof, format and both strict Clippy configurations pass. Stage/runner/inventory/launcher pure checks passed.
- Historical broad debug snapshot after first-Save correction: **53/63 PASS, 10 FAIL** (all preserved), [report and diagnosis](native-broad-debug-regression-689dc52.md). Later exact source and verifier follow-ups are additive evidence, not a rewritten broad result.
- Final exact current targeted debug snapshot: **23/25 PASS**, including all nine new registered workflow cases and full corrected note-image and Location preparation runs; two strict scroll workflow failures retained. Their final narrower same-state/physical Edit follow-up was **0/2**, leaving exact current full scroll/remount/UI admission gates unresolved. The separate current Faction verifier conversion also failed before mutation at an unavailable empty-field accessibility Text interface. Prior passing actual membership and scroll workflows remain separately documented. Do not claim the entire native regression suite passes.
- Exact current optimized Linux local candidate (general host plus native GUI, featureless locked/offline x86_64): both checksum manifests, packaged CLI, real sibling startup with development fixture ignored, no-proxy normal actual GUI persistence, player held/Next/Resume/Stop and **combined first Save** all passed under private virtual X11. See [current optimized proof](native-current-optimized-linux-candidate-proof.md). Local candidate directory: `/tmp/final-linux-candidate-43cf2fc/manager` (not a redistribution artifact).

## Owner approvals still needed

The owner has confirmed Linux first, Apache-2.0 application license, archive-first with explicit permanent deletion, canonical faction memberships and explicit safe per-link visibility, separate private-by-default Item/Thread public cards, and the ephemeral GM-operated puzzle boundary. The following questions remain pending in the [decision register](product-readiness/decisions.md); do not infer answers:

| Decision | Why it matters |
| --- | --- |
| Puzzle runtime/control design | The [TypeScript/web feasibility research](puzzle-runtime-feasibility.md) is complete; no runtime selected or arbitrary plugin execution approved. |
| Recovery retention and durable edit history | Explicit recovery and Save Copy are verified; automatic snapshots, durable Undo/retention/GC policy are not assumed. |
| Artwork metadata | Persisted separate private faction GM banner and NPC focal-position behavior (GM only vs saved player crop) require direction. |
| Multi-pane draft model | Accept one explicit focused owner draft with guarded navigation for initial release, or require independent unsaved drafts surviving tab/pane closure/switching. |
| Rich-note typed internal mentions | Decide whether an exact private mention also contributes durable References/Backlinks; legacy has no canonical format. Existing unknown nodes remain opaque. |
| Explicit note-image presentation | Choose reviewed saved Scene cue workflow or separately confirmed temporary direct image. Never implicitly project private notes. |

Other remaining bounded parity limitations include complete direct continuous/nested rich editing and rich clipboard/cut, complete set of literal fictional stat fields, specialized workspace/camera/catalog coordination, full per-pane editing, and additional directory/card/window fidelity. Proposed crafting, external bestiary/providers/import, inventory automation, additional rules/fields, and companion/network features are not silently promoted into requirements. Consult checklist rows for exact implemented, partial, proposed and deferred status.

## External qualification remaining

1. **Representative Linux physical hardware:** real independent player output on actual second monitor/projector, fullscreen/monitor targeting, mixed DPI, unplug/reconnect/placement loss, representative Wayland and supported desktop, keyboard/IME and dialogs. Virtual X11 software Vulkan is evidence, not physical hardware acceptance. Linux first; Windows/macOS later.
2. **Representative original package compatibility:** owner-provided copies only after verified backup; exercise open/read/save-copy/moved-copy/fresh reopen, confirm record identities, managed assets, workspace and checkpoints, with no loss. Existing synthetic v1–v27 and old-reader tests are not a substitute for the owner's data. Never test the only original.
3. **Distribution/notices:** [exact current compiled input and embedded-asset evidence](linux-current-candidate-notice-review.md) exists, but four upstream root/wrapper notice gaps, MPL exact source availability and complete linked/embedded/system runtime attribution, terms and distribution review remain. No external distribution/NOTICE/legal clearance. Application Apache-2.0 does not waive third-party obligations.
4. Installer/default association/MIME and signing/update policy, final current physical acceptance and explicitly approved requirement deferrals remain release gates. The owner has not authorized removal of the reference app, push, PR, or public distribution.

Until these are resolved, the native candidate can be evaluated locally on synthetic packages; do not declare full functionality parity or retire the legacy reference. The frozen feature branch and all evidence remain available for review and the eventual PR.
