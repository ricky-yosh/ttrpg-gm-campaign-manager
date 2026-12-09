# Optimized Linux stage qualification: commit 01d8fb2

**Status: local engineering candidate only (2026-12-09 evidence snapshot).** This proof records a locked, offline, default-off optimized Linux stage and twelve bounded synthetic qualification cases. It is not full native parity, a user-data acceptance, a physical-device or other-OS qualification, redistribution clearance, or authorization to release. The stage manifest explicitly records `local-staging-only`; its build evidence is `local-review-only`.

## Exact stage identity

- Source revision: `01d8fb2cf3bd84a53226df2d218a4c82e2f605ff`, staged from `git-archive`.
- Target: `x86_64-unknown-linux-gnu`; release profile; Cargo/rustc 1.100.1; `--locked --offline --no-default-features`; no default or additional features. Root Cargo license metadata is Apache-2.0.
- Stage directory: `/tmp/native-parity-focus-stage/manager`. Stage exit: `0`. Manifest SHA-256: `4a7802eb5cb0131ed417130e4d1b37f5f6438608fdae1e067fb32f150f8d1742`. Stage `SHA256SUMS` SHA-256: `8459b389ccd4dd60d798012e075245ae6a6d6e79b518ff74a6bf2c2c96ef6529`.
- Staged CLI `campaign`: 37,010,664 bytes, SHA-256 `83bd31e15232e2fd3abf5da07bfa4958edac633783cf8d84ec9c6fcc59a97ddb`. Staged GUI `campaign-native`: 70,031,984 bytes, SHA-256 `1c50065fcf13bafad94d68a5ee133f3f2004bc1f6798ef1cf472aee993364186`. Stage allowlist contains the two binaries, root `LICENSE`, `README.txt`, manifest and checksums.
- Build-evidence index SHA-256: `e14db0ac85ad89dd53eef545f811ab1488d615b0023b91b41844781bd31190f5`; build-evidence `SHA256SUMS`: `19e30f5714c26175f30d4c30e6affde67299a49f5becebcd91ef1e648502b637`. Per-file CLI build, GUI build, CLI ELF and GUI ELF reports: `62871517ebb0294caa65168448c32605d865d77a7676c62f88f3d614541ad761`, `55a17724fbed78696cc7c3284cdb4caa09371699dc19a6688f14b60e396719d5`, `29baf8f46c6330865a24227f761869c03ab389378406b59ce84e4d79416484f5`, and `c417290ab65d2b8eb143c82f221a25feab650dfa071882beea4e1dc26c8b1719` respectively.
- Packaged stage verifier: `/tmp/native-parity-focus-stage/qualification/stage-verify.exit` is `0`; it checked synthetic CLI save/close/reopen, actual isolated-X11 packaged GUI startup/open and writer lock, sibling CLI launch trace and ignored development fixture. Startup screenshot SHA-256: `5417feb9033ce2e71a8c2e1f2f4505d6c4190f38fd8032fbcda8d7ce784df6ed`.

## Twelve focused qualification cases

The aggregate `/tmp/native-parity-focus-stage/qualification.exit` is `0`; all twelve individual case exit files are `0`. The qualification command sequence is `/tmp/native-parity-focus-stage/run-qualification.sh` (SHA-256 `e02fbaeea93c2469744e4913af518c896b7923685215a4fbedc4ead2ddd6b3c9`) and its final binary pair file is SHA-256 `644699b05d5345730625af53b2eecd7064e3784c34e3dddccc673931391b55bf`. There is no single aggregate JSON report; the individual logs, case reports, and exit markers are the evidence. Cases used synthetic campaign data in isolated Linux X11 environments. A case pass is scoped to its journey, not a substitute for the complete GUI regression registry.

| Case | Focused evidence | Summary evidence SHA-256 |
|---|---|---|
| `stage-verify` | Packaged CLI persistence, exact staged GUI startup/open, writer lock, sibling launch trace, ignored fixture canary. | `stage-verify.log`; screenshot hash above. |
| `lifecycle` | Actual GUI lifecycle and sibling host: saved-only Next, resume, exact independent CLI/GUI readback and held frame. | `f793bac346fe5e9a308ddda5d2e355ea9fec0449b60eb1a91f41b005bb9b0afb` |
| `quick-capture` | Detached recovery and local Session Quick Capture restore/discard; source preserved. | `3d2ad67d3b0ef14c95558e7d6cdf52cf821853ed96c3a9f31d2dfd1ad18dc5b8` |
| `directory-links` | Selected-card plus separate Faction/Location authorization, saved-only refresh, revocation, held output, fresh restore and uncertainty path. | `7ff941a5396bdf8602625aab3fee817ad019d2333c19194c669f9a496ca168f5` |
| `rich-nested` | Actual X11/AT-SPI input with no development `--script` or `--realtime` flags; nested columns, exact Undo/Redo, one save, fresh readback and whole raw equality. | `c7f04cafe1ba23a3b68ec20719a4e840761baf75007151c8a7fb25503fb9a99f` |
| `private-column-range` | Same-column UTF-8 range delete, exact parent path and raw metadata, opaque/right-column retention, local Undo/Redo, one owner update/save and fresh raw readback. | `adb110810e6b26a55090168518e56ef23133326c686f72bdd36d8865f20b1e20` |
| `keyboard-split-retention` | Real keyboard resizing, lower/upper clamping, focus retained through accepted resize worker, exact saved ratio after package reopen, unchanged stopped Player. | Wire `a5b0659e80a91ab0dd4834dcf4313b356fecc817c278d5a6b41ef1e2c34e28cb`; focus trace `dc6e766e206512bae151ed7aaddfcc2d88e4771f0370051b874c546018ce71c9`; reopen readback `af49d975f0cec255104cf9d8233a1b17d8755c20b4fbc435e558ecf9e534583a`. |
| `recovery` | Automatic recovery after abrupt exit; explicit detached restoration; original source unchanged. | `1e831cdbcf9402fab3d0ba71aecfa281923033f23d85377d918bc1aff33cc4ae` |
| `spotlight` | Explicit saved-note image review; paused Next/held Live, resume, confirmed Clear and frozen restart. | `7e2b8bbb813601b798729891db43ac5c44ecfb3ebd0c8e61f1f6fcab433008a9` |
| `large-aggregate` | Large synthetic package Open/Apply/Save and independent exact readback. | `a52a520e3e2007a35742efbce2daab96592af4f48a53a7e452d5b4f7e65d6c44` |
| `gm-thumbnails` | Ten exact scoped thumbnail requests; page/scope/duplicate checks, pixels match, held output and source package unchanged. Replies were 49,915–50,467 bytes. | `e6ffb3a438a0f6a948e60f61ecf73d8d71ad3be260e56c8f1acd4ab5dd6de08d` |
| `benchmark` | Synthetic map-heavy package: full/compact replies through independent host processes. | `214da34df957fe19920591babd5593b490412411178f130f53b93e42a74c4f87` |

The nested GUI verification is the corrected actual-interaction path. An earlier aggregate that invoked the development-only scripted harness against a release GUI is separate historical evidence and remains exit 1; this twelve-case aggregate uses the native X11/AT-SPI verifier and its exit 0 does not rewrite that prior result.

## Benchmark observations

The synthetic benchmark package had 11 maps and one asset. Full `campaign.open`/`campaign.inspect` payloads were 142,757,381 bytes; compact replies were 2,134 bytes. Full `map.list` was 142,756,134 bytes; compact was 1,341 bytes.

| Method | Full wire / parse | Compact wire / parse |
|---|---:|---:|
| `campaign.open` (one observation) | 721.56 ms / 253.69 ms | 170.31 ms / 0.07 ms |
| `campaign.inspect` (3-observation warm median) | 560.04 ms / 263.17 ms | 0.13 ms / 0.02 ms |
| `map.list` (3-observation warm median) | 584.53 ms / 272.38 ms | 0.07 ms / 0.02 ms |

This synthetic result is host-load and page-cache dependent; it does not set representative hardware latency, FPS or memory budgets.

## Dependency notice and runtime scope

The current target-filtered locked Cargo inventory is `/tmp/native-parity-focus-stage/rust-license-inventory.json`, exit 0, SHA-256 `429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae`. It is byte-identical to the prior `5a7f37e` stage inventory and uses the same headless/native lock hashes (`9882f6a3227bf875ca0c0278cccdec8da20017793550f713c54a68e713efb94f` / `6d0c2d3a2b5b815920dc2fff1d14bdb61978d3935fb1700f476572f100934714`). It has 479 resolved package rows; Cargo compiler-artifact records account for 233 CLI and 330 GUI package identities, with 98 shared and 465 distinct. Fourteen resolved inventory rows have no compiler-artifact row in these two builds. All 34 rows lacking local top-level notice candidates have compiler-artifact rows; all 15 MPL-identified packages have GUI target compiler-artifact rows. Compilation evidence is not proof of final static/dynamic link inclusion or shipped-component scope.

Existing bounded notice triage found pinned upstream root candidates for 30 of the 34 top-level gaps. `genawaiter`, `genawaiter-macro` and `pack1` have no located bounded root/wrapper candidate; `libwebp-sys` has vendored WebP `COPYING`/`PATENTS` candidates but its wrapper notice remains missing. The 15 MPL-identified packages (13 Symphonia, `opuscule`, `spellbook`) have candidate evidence, not compliance. Spellbook reports dirty packaged VCS metadata, so a publisher commit alone does not identify the exact source form. Eight packages have bounded nested notice candidates, eleven scans were truncated, 446 publisher VCS pointers are metadata hints and six packages report dirty VCS state. See the existing [bounded notice/source triage](linux-notice-triage.md); it remains candidate evidence, not clearance or a generated notice bundle.

The current ELF reports show four immediate `DT_NEEDED` entries (`libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, `ld-linux-x86-64.so.2`), no reported RPATH/RUNPATH, GLIBC strong requirements through 2.35 and weak 2.39. This is not a complete dynamically loaded graphics/portal/runtime boundary or minimum-OS finding. Earlier exact-binary review found embedded Inter fonts and Chromium-derived cursors in a different optimized candidate; the 01d8fb2 ELFs were not byte-rescanned for those assets. Exact linked/embedded/system components, applicable attributions, MPL source and recipient instructions, wrapper gaps, third-party terms and owner/legal review remain open. Checksums do not authenticate the stage.

## Qualification boundaries and remaining gates

This stage is an optimized Linux synthetic qualification, not the whole GUI registry. The serial 101-case non-fixture regression still runs from frozen source `4ae4bae`, not `01d8fb2`; at the latest status observed it had completed 77/101 cases (67 passed, ten exited 1) with case 78 active; nine initial failures have separate reviewed corrected actual passes, and artwork-knowledge is under diagnosis. That result is incomplete, from older source, and must not be presented as a pass for this candidate. A fresh 105-case full registry for the same product with corrected verifier-only source is queued; that run and the newer uncommitted beat-title slice are not covered by these twelve cases; beat-title recovery changes remain unaccepted and outside this stage's source commit and hashes.

Owner-supplied, independently verified backup campaign data is unavailable, so user-data compatibility remains open. Physical Linux second-monitor/projector, fullscreen placement, mixed-DPI and reconnect/readability tests remain open. No actual macOS or Windows build/install/runtime is qualified. Distribution packaging, source availability, legal clearance, signing, installer/file association, update/rollback and supported distro/driver gates remain. Puzzle runtime is separately deferred. Preserve the React/Tauri reference and originals until the owner-approved cutover gates are met.

**Later progress:** the planned intermediate 105-case registry was superseded before any action by the newer verified product `30a5f0f` and its queued 107-case registry. This does not change the `01d8fb2` stage or any of the twelve recorded outcomes.
