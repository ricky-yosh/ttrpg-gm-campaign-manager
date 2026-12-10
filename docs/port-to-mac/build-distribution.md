# macOS build, staging, installation and release qualification

Research only; audited source baseline `dcf54a16964e6ea7e73c67429558cb18e780f8f2` (native parity), Rune pin `7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a`, 2026-12-10. macOS is the primary local-use target for this port plan; Linux remains the development and regression environment. No macOS build, hosted job, install, signing or publication has been performed.

## Existing capabilities and evidence

* The root Rust workspace contains core, media and host CLI, not Rune. The nested `apps/campaign-native` workspace owns the patched Rune/Winit/WGPU/AccessKit dependencies; preserve both lockfiles and feature boundaries. Host and GUI are separate sibling executables, not a WebView or Tauri shell.
* The existing [macOS engineering preparation](../native-macos-preparation.md), [manual workflow](../../.github/workflows/native-macos.yml), [stager](../../scripts/stage-macos-native.py) and [portable tests](../../scripts/test-stage-macos-native.py) are useful starting points. Do not build another package manager or replace this work just to get a first local launch.
* The existing workflow pins Rust 1.100.1, uses `macos-15`, asserts `uname -m = arm64`, runs root all-feature tests and strict Clippy, native default/all-feature tests and strict Clippy with `CAMPAIGN_HOST`, builds both optimized default-off binaries, stages and smokes the CLI, and uploads the tar archive/hash/build logs. It requires an authorized published revision and manual dispatch; it is not evidence of a finished job. The [runner-images primary source](https://github.com/actions/runner-images/blob/main/README.md) inspected during this research identifies `macos-15` as arm64 and `macos-15-intel` as x64. Check the exact image and Xcode versions in every future job.
* The stager requires Darwin, enabled Python assertions, a clean committed checkout, fresh default-off optimized Cargo JSON artifacts and native-architecture Mach-O executables. It logs `otool -L`, writes a five-file payload plus manifest/checksum files, verifies byte hashes/modes and excludes extras/symlinks. It performs a synthetic CLI new/NPC/save/close/reopen/empty-presentation smoke via bounded stdio RPC. This is neither GUI execution nor a complete migration/contract suite. Its layout is:

  ```text
  manager/
    Campaign GM.app/
      Contents/
        Info.plist
        MacOS/
          campaign-native
          campaign
    LICENSE
    README.txt
    manifest.json
    SHA256SUMS
  ```

* `Client::start_with` in [client.rs](../../apps/campaign-native/src/client.rs) already resolves a sibling host using `std::env::current_exe()`, with a development environment override and checkout-debug fallback. Keep siblings together and prove the bundle starts without the override or an existing development checkout. Require installed release behavior to fail visibly when its sibling host is missing, without a compiled-in debug fallback or ambient override; retain overrides only for explicit development/test contexts. This is a port gate, not an assertion about current behavior.
* Research-only cloud verification performed: `python3 scripts/test-stage-macos-native.py` passed 3/3 placeholder artifact/layout tests. Root `cargo tree --locked --offline --target aarch64-apple-darwin` default-off and all-feature normal/build resolution succeeded. The equivalent nested GUI resolution stopped at uncached macOS-only `rfd 0.17.2`; this is a cache availability failure, not a compiler/platform failure. Only `x86_64-unknown-linux-gnu` Rust target is installed. There is no Apple SDK or runnable macOS engine here. Do not label source inspection or Linux unit tests as Mach-O, AppKit or Metal qualification.

## Target and dependency policy

| Scope | Current support / risk | Recommendation and verification |
|---|---|---|
| CPU/OS | Rust supports aarch64-apple-darwin (Tier 1) and x86_64-apple-darwin (Tier 2 on inspected upstream main); Rust toolchain support is not proof of dependency/application support. | First establish owner Mac architecture, OS and actual display hardware. Provisional baseline: Apple Silicon macOS 15+ with first supported OS explicitly tested (adjust if owner needs older system). Revalidate pinned compiler's `rustc --print deployment-target`. Intel/Rosetta support is optional until owner need is established; do not publish an Intel or universal claim without testing both host and GUI. |
| Metal | Rune default enables its native Metal backend on Mac and wgpu Metal support; pinned `crates/rune-gpu/src/backend.rs` gates precompiled native Metal libraries at macOS 13 and falls back to wgpu below the floor. Linux software Vulkan cannot measure macOS rendering. | Keep Rune default at first; record chosen backend and actual hardware; use Rune's documented `RUNE_GPU_BACKEND=wgpu` only for controlled diagnostic comparison, not to silently hide default-backend failures. Validate on native GPU, including display reconfiguration and sleep/wake. |
| Rust/native C toolchain | `webp 0.3.1` depends on `libwebp-sys 0.9.6`; its cached `build.rs` uses cc to build vendored WebP/sharpyuv C with aarch64/x86-specific options. Core uses Turso 0.8.0/0.8.3 internals; resolved graph includes build-time bindgen/clang-sys; all-feature legacy SQLite uses rusqlite/libsqlite3-sys bundled. | Xcode/CLT, Clang, arch-matched compiler/linker, Python 3.11+, Rust 1.100.1. Check libclang discovery if actual bindgen activation needs it, not a preemptive blanket Homebrew install. Record Xcode SDK path/version and network-free locked rerun conditions. Verify bundled code compiles on Apple Silicon; separate build of opt-in legacy adapter, not included silently in release. |
| Platform deps | Pinned Rune `crates/rune/Cargo.toml` explicitly target-selects objc2/AppKit/Metal, arboard (macOS text pasteboard), rfd and AccessKit macOS. X11/portal/AT-SPI alternatives are Linux targets; patch for `accesskit_atspi_common` is Linux-scoped. | Keep pinned sources and inspect actual target build artifacts; don't substitute Wayland/Vulkan packages, MoltenVK, custom native UI or Tauri. Capture all linked dependencies using Mach-O inspection, not Linux `ldd`. |
| OS floor | Current stage Info.plist omits `LSMinimumSystemVersion`; current workflow has no explicit deployment target. Swift/Objective-C SDK API availability, Metal shaders, vendored deps and tested OS range may constrain the app beyond Rust's target floor. | Set and record a common `MACOSX_DEPLOYMENT_TARGET` only after support baseline is agreed. Inspect both binaries' `LC_BUILD_VERSION`/minimum OS using `vtool -show-build` or `otool -l`. Match plist minimum to effective supported baseline; execute on oldest actual promised OS. |
| Universal | Current stage requires native architecture but merely looks for current arch in `file` output; no universal-slice checking. | Native-arm64 pair is minimum local deliverable. If later needed, build locked arm64 and x86_64 pairs, verify each independently, combine corresponding binaries with `lipo`, validate both slices, sign afterward, and test native Intel as well as Apple Silicon; Rosetta execution alone is insufficient for Intel GPU/display support. |
| Cross-compile | Rust upstream documents Clang plus Mac SDK for C/linking; adding a rustup target alone is insufficient here. | Prefer native Mac host or authorized hosted Mac runner. Linux analysis can validate target-gated code and tooling tests, not distribute binaries or satisfy AppKit tests. Do not fetch unofficial SDKs. |

### Native clean build recipe (proposed future acceptance, not executed)

Use a clean committed checkout of the selected exact source, not an arbitrary older Linux artifact. Verify `sw_vers`, `uname -m`, `xcode-select -p`, `xcrun --sdk macosx --show-sdk-path`, `xcrun --sdk macosx --show-sdk-version`, `clang --version`, `rustc -vV`, `cargo -V`, and target/deployment values. Ensure `rustfmt` and `clippy` components are installed for 1.100.1. Run with ordinary user privileges. First confirm the owner OS; for an agreed macOS 15 minimum an example is:

```sh
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
export RUSTUP_TOOLCHAIN=1.100.1
export MACOSX_DEPLOYMENT_TARGET=15.0
cargo fmt --all -- --check
cargo test --workspace --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

scratch="$(mktemp -d)"
CARGO_TARGET_DIR="$scratch/headless" cargo build -p campaign-cli --bin campaign \
  --release --no-default-features --locked --message-format=json > "$scratch/host.jsonl"
export CAMPAIGN_HOST="$scratch/headless/release/campaign"
cargo fmt --manifest-path apps/campaign-native/Cargo.toml --all -- --check
cargo test --manifest-path apps/campaign-native/Cargo.toml --locked
cargo test --manifest-path apps/campaign-native/Cargo.toml --all-features --locked
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --locked -- -D warnings
cargo clippy --manifest-path apps/campaign-native/Cargo.toml --all-targets --all-features --locked -- -D warnings
CARGO_TARGET_DIR="$scratch/native" cargo build --manifest-path apps/campaign-native/Cargo.toml \
  --bin campaign-native --release --no-default-features --locked --message-format=json > "$scratch/native.jsonl"
unset CAMPAIGN_HOST
python3 scripts/test-stage-macos-native.py
python3 scripts/stage-macos-native.py --host-log "$scratch/host.jsonl" \
  --native-log "$scratch/native.jsonl" --output "$scratch/manager"
```

If initial dependency fetch is needed, do it once with both lockfiles on the native host and record provenance; `--offline` is appropriate after the complete cache exists. Do not rewrite dependency versions to get a quick green build. Use independently fresh target dirs for release evidence to avoid test outputs or stale artifacts masquerading as optimized builds. Record clean HEAD before and after both builds, with no intervening source changes; a clean checkout and Cargo `fresh:false` alone do not cryptographically bind independently supplied logs to a revision. Current workflow should eventually use this evidence discipline and record both default/all-feature suites, exact Rust version, SDK/CLT/deployment environment, lockfile digests, linked library output and signed/notarized status separately. Continue existing Linux CI. CI may validate compilation and tests on macOS; a hosted Mac is virtual, not a physical projector acceptance environment.

The existing root actual-schema harness [verify_output_schemas.py](../../crates/campaign-cli/tests/verify_output_schemas.py) (requires jsonschema 4.26.0 as Linux CI) should be run on Mac as well. Ensure the exact staged optimized sibling host handles the real public schema/CLI journeys, rather than only a checkout-debug host. With jsonschema installed in a dedicated environment, run `CAMPAIGN_HOST="$scratch/manager/Campaign GM.app/Contents/MacOS/campaign" <venv>/bin/python crates/campaign-cli/tests/verify_output_schemas.py` (replace `<venv>` with the actual environment path). Preserve distinct evidence for release, debug replay and dev fixture roles; never include `campaign-debug`, Rune tooling/dev fixtures, real campaigns or private logs in the release payload. Keep full current synthetic native GUI registry on Linux; port the interaction driver rather than weakening assertions for Mac (see GUI acceptance plan).

## Bundle and file associations

Current stage supplies minimal Info.plist including executable, identifier `io.github.ricky-yosh.campaign-native`, name, version, APPL package type and high-DPI flag. It has no icon, no deployment minimum, no document-type declarations or OS open-event integration. It is local engineering-only support; an archive is not an installer.

1. Verify ordinary double-click app launch from Finder (not just terminal executable), move/rename the bundle, start/quit/reopen under clean environment and from a path containing whitespace/Unicode. Preserve the sibling executable arrangement and fail visibly if the host is missing. Log safe diagnostic breadcrumbs without campaign contents.
2. Add explicit bundle metadata only after agreeing supported OS, user-facing branding/version and stable bundle identity. Include application icon and notices/credits/resources as applicable. Record `plutil -lint` and actual Finder/Dock identity, top menu, About and correct termination behavior.
3. Register **directory package** `.campaign` as a custom UTI (identifier distinct from app identity, conforms to `com.apple.package` and appropriate content type). Use `UTExportedTypeDeclarations`, extension tags, `CFBundleDocumentTypes`, `LSItemContentTypes`, Editor role, and package treatment as appropriate for supported systems. Confirm Apple docs and native behavior; do not claim registration merely by adding plist keys. Folder picker must handle package selection itself; Save/Save Copy must not enter/delete/reuse an existing package. Avoid forcing default handler over legacy Tauri or globally changing owner settings without approval.
4. App presently parses process argv in [main.rs](../../apps/campaign-native/src/main.rs) via [launch_candidate.rs](../../apps/campaign-native/src/launch_candidate.rs); Finder / LaunchServices emits Open Documents events that may arrive in an already-running app. Pinned Rune has `App::on_open_files` and headless open-file-event support (`crates/rune/src/open_url/incoming`, `crates/rune/src/tooling/headless/app_tests.rs`, `tooling/headless_run.rs`). Use that path, revalidate all paths through the existing launch policy and existing campaign lifecycle reducer; no replacement AppKit app delegate for a capability Rune already offers. Prompt for one file if a batch arrives; do not auto-open files or draft-discard multiple campaigns. Cold launch, warm launch, Cancel / Save / Discard, active hold/Stop and same-package handling are required.
5. Verify `open -a` with disposable copy, Finder double-click, Open With, app-local Open with a native picker, rename/move/relaunch, drag/drop if approved, rejected invalid extensions/file URIs/interior file paths, literal spaces/Unicode/normalization and multiple selected packages. No file association tests on sole originals. Native lifecycle tests must include Cmd-Q and window close with pending draft; application Quit is not identical to red close button.

Exact package declaration should be confirmed against [Apple package documentation](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/DocumentPackages/DocumentPackages.html) and [Apple document types Info.plist documentation](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundledocumenttypes), both authoritative references pending live retrieval as described below. No document association is implemented by this research.

## Local engineering versus distributed release

**Local gate:** build on owner Mac, verify asset hashes and architecture, run the ordinary bundle without dev flags, complete synthetic native acceptance then use an independently verified copied campaign. No requirement to buy a membership merely for a local native build. A linker may insert an ad-hoc signature, especially on arm64; "unsigned engineering" means not a Developer ID signed/notarized distribution candidate, not a promise that the Mach-O contains no signature. Inspect actual signatures. Downloaded/archived unsigned apps may be blocked by Gatekeeper; no recommendation to disable it, remove quarantine globally or bypass OS security. Prefer locally building in a trusted checkout for this first gate.

**Distribution gate, only when owner separately authorizes it:**

* Freeze exact version and build inputs, add finished license/notice bundle and bundle metadata. Audit actual compiled and linked Darwin inputs, embedded fonts/shaders and statically bundled WebP etc. Linux notice work documents unresolved third-party wrapper/root notices and MPL issues in [current candidate notice review](../linux-current-candidate-notice-review.md); derive a target-specific inventory from actual macOS builds rather than treating Linux counts as macOS counts. Project Apache-2.0 is not blanket clearance. Include source availability and applicable redistribution obligations before publishing.
* Choose ordinary Developer ID distribution outside Mac App Store initially if distribution becomes necessary. An App Store sandbox changes file selection/recovery and helper access semantics; defer until a separate explicit design and entitlement review. Do not add unrelated Accessibility, Screen Recording, Automation, network, microphone or Full Disk Access permissions. VoiceOver consuming provided accessibility elements should not require the app itself to control other apps. AX/UI automation helper permission is a tester concern; actual capture permissions and native file restrictions should be tested with a normal user account.
* Obtain owner-authorized Developer ID identity via Apple membership; keep signing keys/credentials in approved secure storage and ephemeral CI keychains only, never in repo, user campaign, stdout, or artifacts. Sign nested executable(s)/code and then outer app bundle inside-out with appropriate hardened runtime and minimal reviewed entitlements; no generic signing via `--deep` to hide missing nested-sign steps. Test current sibling helper layout with Apple tooling; do not assume helper needs separate sandbox/mach services or relaxed library validation.
* Verify both executables and app after signing (`codesign --verify --strict --verbose=2`, signature inspection, nested architecture/minimum OS). Archive by a tool preserving .app structure; submit proper archive/container to Apple notary service using supported `notarytool`, inspect successful log, staple the ticket to supported app/DMG, validate stapled ticket and Gatekeeper assessment (`spctl --assess --type execute --verbose=4`). Confirm actual quarantined downloaded artifact under a separate ordinary account/Mac at oldest supported OS. Recompute all final hashes after signing/stapling; prior unsigned manifest is different evidence. Do not mutate the signed app afterward.
* For private/local packaging, a drag-and-drop .app archive is reasonable; for later distribution prefer a straightforward signed/notarized DMG if needed. A privileged .pkg/install daemon/update system is not justified by first local use. If installing or updating, preserve independent campaign directories and recovery data, test upgrade/rollback on copies (including backwards schema constraints), ensure app trash/uninstall never removes campaigns. Do not make automatic schema downgrade promises or remove Tauri. Any automatic update channel and signing policy needs owner approval.

Primary Apple references for these future tasks: [signing Mac software with Developer ID](https://developer.apple.com/developer-id/), [notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), [hardened runtime](https://developer.apple.com/documentation/security/hardened_runtime), [TN2206 macOS code signing in depth](https://developer.apple.com/library/archive/technotes/tn2206/_index.html), [minimum system version](https://developer.apple.com/documentation/bundleresources/information-property-list/lsminimumsystemversion). Verify against current Apple documentation, command help and real Mac before executing a release signing process; this is a proposed plan, not a validated signing recipe.

## Acceptance and estimated remaining work

Engineering estimates are **person-days**, including first-pass implementation/tests, not elapsed queue or hardware-access delay. Reuse existing code; unknown upstream failure may expand estimates. Scope is build/packaging only; product features, GUI behavior testing and copied-campaign verification are separately estimated.

| Work | Estimate | Gate / passing evidence |
|---|---:|---|
| Environment, deployment target, native first build/locked tests | 1–3 days | Native Mac arm64 target; exact toolchain, SDK and deployment recorded; clean root/native default/all-feature suites and strict Clippy; no Rust dependency changes without review. |
| Strengthen engineering pack stage/CI provenance | 1–2 | Existing portable parser/layout tests plus actual native stage; archive SHA, exact binary identities, SDK and `otool` evidence, intended arch and both version load commands; actual schema replies; no extra dev binaries. |
| Bundle metadata and Finder association through Rune | 2–4 | Cold/warm native open, package picker, invalid batches, dirty draft and Presenter lifecycle safety, regular move/install/relaunch and proper app identity. Internal route tests cloud-verifiable; actual Finder/LaunchServices Mac-only. |
| Local smoke and handoff packaging | 0.5–1 | Finder launch, normal environment, no development path/credentials, verified archive payload, ordinary account and safe copied package only. |
| Additional Intel/universal if required | 2–4 + hardware access | Correct two architecture slices, locked builds, native Intel GPU/OS tests, no wrong-arch helper, signed assembled artifact if distributed. |
| Notices/attribution + distributed signing/notary workflow (separate authorization) | 3–7 + external review | Exact macOS shipped notices obligations addressed; approved credentials, hardened-runtime/nested signing, notarization ticket, Gatekeeper on quarantined artifact, final signed hashes and independent install/uninstall. Legal/account/hardware blockers are not included in time estimates. |

Hosted/physical split: Linux can exercise both workspace tests, topology and pure package/event reducers, portable stager/unit tests and test-driver parsers. Hosted macOS can compile, link, run core/CLI/RPC suites, stage, inspect signatures/deployment and, if GUI session is supported, run limited actual app interactions. Owner Mac on actual display(s) is required for default GPU, real Retina/non-Retina and Spaces behavior, physical projector target selection/hotplug/disconnect safety, representative IME/keyboard, actual VoiceOver and file-dialog conventions, user account security prompts, Gatekeeper install/launch and local campaign-copy performance. Follow [existing physical checklist](../native-physical-qualification.md) in addition to port-specific acceptance. No representative campaign contents in hosted CI. Never send or open the only source package, never turn private canaries into shared screenshots; use synthetic records for screenshots.

## Source and access notes

Verified primary sources during research:

* Project source and pinned dependency source inspected locally as described above, including exact Rune Cargo features, shader backend gating, file-open hooks, macOS harness sources and Rune CI ([Rune .github/workflows/macos-tests.yml](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/.github/workflows/macos-tests.yml), native Mac automated tests with virtual Metal capability limits). Rune itself already gates platform-specific dependencies and has upstream Mac tests; neither by itself proves this app's macOS success.
* Rust maintainers' [Apple Darwin target support source](https://github.com/rust-lang/rust/blob/main/src/doc/rustc/src/platform-support/apple-darwin.md), retrieved via GitHub connector: native Rust target names/tiers, host OS floors, deployment target override, Mach-O, SDK/Clang requirements. Rolling upstream source, so confirm actual 1.100.1 compiler rather than deriving an app floor from it.
* GitHub [runner-images README](https://github.com/actions/runner-images/blob/main/README.md) and [hosted runner docs source](https://github.com/github/docs/blob/main/content/actions/reference/runners/github-hosted-runners.md), retrieved via GitHub connector: arm64/intel labels and virtual machine/runner limitations. Workflow image versions can change; record actual running image.
* Direct HTTPS to Rust/Apple/GitHub Docs web sites returned proxy HTTP 403 in this environment. Apple documentation links above remain authoritative pointers but their current page contents were not live-inspected; Apple-specific packaging/signing recommendations must be verified against the real OS/official docs before implementation. This limitation does not prevent first native local build planning, and no notarization/association/physical qualification is claimed.
