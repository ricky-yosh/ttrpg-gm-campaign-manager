# Optimized Linux stage qualification: commit 30a5f0f

**Status: local engineering candidate only.** This evidence records one exact locked/offline optimized Linux stage and its 14 focused synthetic qualification journeys. The stage build passed, and the third independently frozen 14-case focused aggregate passed in full, as recorded below. The two prior aggregates remain exit 1 and immutable; separate targeted corrections were not substituted for those original results. This is not full native parity, owner-data acceptance, physical-device or other-OS qualification, redistribution clearance, or release authorization. The package manifest says `local-staging-only`; build evidence says `local-review-only`.

## Exact stage identity

- Source revision: `30a5f0fbdbf93f87d32f9b1b8ab4ab1eb718bc75`, built from a clean Git archive. Target `x86_64-unknown-linux-gnu`, release profile, locked/offline Cargo 1.100.1 / rustc 1.100.1, default features disabled, no additional features.
- Stage directory: `/tmp/native-parity-release-candidate-retry/manager`; stage exit `0`. An earlier clean build attempt at `/tmp/native-parity-release-candidate` exited 1 due to the intentional 1.5 GiB free-space reserve guard during native dependencies, with no published artifact or GUI actions. The retry reclaimed only verified generated Cargo targets (not original/legacy data, source or evidence) and retained the same reserve and clean exact source.
- Manifest SHA-256 `83b4b5aae74511e2c65bdf30ad0fe37c2315925d5e9af9e2436e238ece1c78a2`; stage `SHA256SUMS` SHA-256 `6efc4ac1d0b9b976b0008478211633daf561d83109e0aba4257874f6bd8f0275`.
- CLI `campaign`: 37,010,680 bytes; SHA-256 `c7cec47cf8aeca5d929785a0040f19a00501970a7f68e2ac631fc25d063f24cb`.
- GUI `campaign-native`: 70,104,272 bytes; SHA-256 `55bb710e5706337bcc012d8e3098138eeb3445991d1d6dcceaf39b5cb014f39c`.
- Build-evidence index SHA-256 `d049c20fd7f94711e762c5487ce978c957422d9cac078830c5d485c67d36ceb8`; CLI/GUI build and ELF reports are recorded in that index. Stage pair file SHA-256 `2cbf461c3f2c8afd3a58e7a7ec46304f302b14b89525a1b4b26d58abd12fcb72`.
- Stage verifier exit 0. It checked packaged CLI synthetic save/close/reopen, isolated X11 GUI startup/open with a synthetic writer lock, sibling campaign-host launch trace, and ignored development-fixture control. Stage verifier log SHA-256 `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435`; startup screenshot SHA-256 `05c4583ea545bf0c5a6b999a1c14ed159012ba0b9e53faba980f2b87808e3b53`.
- The pinned stage CLI schema consumer exited 0 after checking 397 actual successful responses against all 142 advertised Draft 2020-12 schemas (log SHA-256 `866a22c847dbe32eeb4a3d304849476842bda3b21197d2ce19d9586ec8c442f7`).

## Original 14-case focused qualification

The original qualification aggregate is `/tmp/native-parity-release-candidate-retry/qualification.exit`, value `1`; command sequence SHA-256 `eb872dc3980a0c804f4bb4a9b9f02f5351255201d492f291b9c07cf216511f97`. Thirteen cases exited 0; `gm-thumbnails` exited 1 on the center-pixel check at transitional Y=1543. Its assertion measured gray `(111, 131, 109)` instead of expected magenta `(220, 80, 150)` before the thumbnail had stable bounds. The original run log SHA-256 is `2c8b1c90ffdb708acd26208cd365b317b135b2eb216815a084424c3340f47ac4`; wire SHA-256 `3853c783d30619557f9adfcbfef61396ad270590535a06cb488052a74cc986aa`. This original failure remains preserved.

| Case | Bounded journey and result | Evidence SHA-256 |
|---|---|---|
| `stage-verify` | Packaged CLI persistence; actual isolated X11 packaged GUI open and writer lock; sibling-host trace; ignored fixture control. PASS. | Log `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435` |
| `lifecycle` | Synthetic GUI lifecycle, Presenter and campaign reopen/readback with held-output checks. PASS. | Report `5e4cf0bbbbad066f3d43f69e2154e26528c29b1c30ba6058f1c08e8b0471f544` |
| `quick-capture` | Session Quick Capture source and local detached recovery; exact source preservation. PASS. | Report `759a5f0f5aedeed52f9290ef13011a324a833f1dc5e2fa2a100e1c025d87b64e` |
| `directory-links` | Public Faction/Location directory authorization, saved-only refresh, revoke/held output and independent reopen. PASS. | Wire `47d9503e40757e094395f497efa98b085f750e90aa108e5b080e4c31b816718e` |
| `rich-nested` | Actual X11/AT-SPI input, nested columns, Undo/Redo, single save and whole raw readback. PASS. | Report `6fd8505fc0f4b150f6bb8fc53ffc0ec09f85b9583270d4e5ff664dd26043e1de` |
| `private-column-range` | Exact same-column UTF-8 range operation, local Undo/Redo, raw metadata and opaque sibling retention, save/reopen. PASS. | Report `3aff0c9c1309bbbb9dadae506744003189eeea00d0f117328bef801ae2ce5c7e` |
| `keyboard-split-retention` | Real resize keys, focus retention through worker update, persisted ratio and stopped Player after reopen. PASS. | Wire `6983896fa653ea289afb8f831d24b3f582090859494ceeae1bc5a47010ee5c59` |
| `beat-title` | Exact existing Session beat title local recovery and separately saved detached copy; source preserved. PASS. | Report `e45b2ebad69be54db7927f631a04fcfd3e1a66a4efa7e2c5be4e38a59dc3301f` |
| `h2-continuous` | Bounded exact root/column H2 edit, marks, local history and raw/reopen checks. PASS. | Report `a5a54a733de0a537fc4765667924c5b21cc74279e69bb93d72451e645135f43d` |
| `recovery` | Automatic recovery after abrupt synthetic exit and explicit detached restore; original source unchanged. PASS. | Report `51014166ca1f19acce585b24d49e1cd67fa56b2fed8dbdc215ce011b4d02fe28` |
| `spotlight` | Saved-note image spotlight with paused/staged presentation, Clear and restart checks. PASS. | Report `9763ff8f7d01a7c814c20ff9ea7cb061a53c3b747ee4b125dfe1766fd28dbf5f` |
| `large-aggregate` | Large synthetic package Open/Apply/Save and exact independent readback. PASS. | Report `cc681453d1170768a96052830b79300959f4f8cc1b6dbffb90851ffa8e3164cb` |
| `gm-thumbnails` | Ten bounded thumbnail requests, exact page/scope and duplicate checks, held output and unchanged source. **Original run FAIL at a transitional frame; separate settled-geometry retest PASS (see below).** | Original failed log `2c8b1c90ffdb708acd26208cd365b317b135b2eb216815a084424c3340f47ac4`; original wire `3853c783d30619557f9adfcbfef61396ad270590535a06cb488052a74cc986aa` |
| `benchmark` | Synthetic 11-map/one-asset package; full/compact replies in independent host processes. PASS. | Report `ce6d81cb18d9b845151e075d04e975ae4ba5db953d7b9780639c45918cbe462c` |

### Separate settled-geometry thumbnail retest

Fresh exact-pair evidence is `/tmp/native-latest-optimized-thumbnail-stable-geometry-retest/evidence/report.json`, SHA-256 `0375a76fa5cf9143c21ccbf2b5614c321a516d075ac86823a7aa2c840e3bdeb4`. Its candidate identities match the stage CLI and GUI hashes above. It records the transitional Y=1543 gray observation with `stableBounds:false`, then observes the same thumbnail at current Y=1520 with the expected magenta pixel `(220, 80, 150)` twice at stable bounds. The retest passed all four exact RGB checks, 55 closed successful sent/ACK pairs, ten exact scoped thumbnail requests with 49,915–50,467-byte replies, and no forbidden mutations. Held PNG bytes match (`f487148f7402d374f77a32835b2832fa8fc3df0255489ffcd731857dc676d8c9`), raw source readback is unchanged. Wire SHA-256 `93e5c632fa1721d9282ae599642b57c1ba56288f23fa347aa7187e3a51a26661`; next-page observations `1f3918fc8ff7826d09474b82fd78f0b59015bd0dbbcfca2aa43811b0f61144d8`. Independent review approved; verifier-only correction commit `fd29cb0`. This is a separate corrected selected-case run; the original stage aggregate remains exit 1 and is not represented as 14/14.

## Synthetic benchmark observations

Report SHA-256: `ce6d81cb18d9b845151e075d04e975ae4ba5db953d7b9780639c45918cbe462c`. Package: 11 maps and one asset. Compact wire sizes: 2,146 bytes for `campaign.open`/`campaign.inspect`, 1,341 bytes for `map.list`; full sizes were 142,757,393 and 142,756,134 bytes respectively.

| Method | Full observation | Compact observation |
|---|---|---|
| `campaign.open` (one observation) | 1,288.49 ms wire; 628.13 ms parse | 118.76 ms wire; 0.07 ms parse |
| `campaign.inspect` (3-observation warm median) | 479.34 ms wire; 288.77 ms parse | 0.09 ms wire; 0.03 ms parse |
| `map.list` (3-observation warm median) | 519.97 ms wire; 261.83 ms parse | 0.06 ms wire; 0.02 ms parse |

These timings depend on host contention, disk and page-cache state. They do not establish representative latency, FPS or memory budgets.

## Inventory and runtime scope

The current inventory exit was 0; its SHA-256 `429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae` is byte-identical to the prior `5a7f37e` stage. It contains 479 target-filtered package rows; 34 lack a top-level local notice candidate, 15 declare MPL metadata and one lacks declared license metadata. Compiler evidence contains 290 CLI and 411 GUI compiler-artifact records (plus 43/57 build-script events). Normalized inventory identities are CLI 233, GUI 330, 98 shared, union 465; all 465 match inventory rows. Four workspace roots plus `errno`, `euclid`, `fax`, `glow`, `khronos-egl`, `rune`, `termcolor`, `tiff`, `time-macros`, and `zlib-rs` are outside that compiler-identity union. The 34 no-top-notice rows and 15 MPL rows do occur in compiler identity evidence. Compilation records and build-script link requests do not prove exact linked or redistributed components.

ELF reports describe x86-64 PIEs with `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, and `ld-linux-x86-64.so.2` as immediate `NEEDED` entries; no RPATH/RUNPATH was reported. GLIBC version needs reach strong 2.35 and weak 2.39. Dynamic runtime loading, GTK/desktop dependencies, embedded assets, source offers and attribution remain unreviewed. Inventory exit 0 is not legal clearance or a notice bundle. See the [bounded notice/source triage](linux-notice-triage.md) and [prior stage notice review](native-focus-optimized-stage-proof.md#dependency-notice-and-runtime-scope); the exact wrapper/root gaps, source-form and linked/embedded scope remain open.

## Remaining scope and gates

The newest full GUI registry uses verifier/documentation source `fa861d5` and contains 105 non-fixture cases plus two development-fixture cases (107 total); it is now complete, separately. No registry result is included in this stage proof. A fresh 14-case optimized qualification rerun uses the same exact staged binaries and clean verifier-only source `fd29cb0` with the settled-thumbnail correction, in `/tmp/native-parity-release-candidate-corrected-qualification`. The second aggregate completed with 13 passes, including the corrected thumbnail (report `ef5f58bcec410d3fd1b31298f595d593d84d9cf01fcab52b6592e518b62d523a`), and one lifecycle failure (explicit Save clean-state wait). That failure has a separate exact-pair full passing retest (report `7348de1c48b4d5cc81beb500f4475576201634161a2f2b4c44aff32df0417efa`) after a fresh elapsed/current Save admission, with all original privacy, held, saved-only and raw readback assertions retained; see [separate lifecycle disposition](native-regression-dispositions.md#separate-corrected-optimized-requalification-lifecycle-timing). Both original aggregates remain exit 1; neither is rewritten. Owner-supplied backup-package compatibility, physical Linux monitor/projector, actual macOS/Apple Silicon, Windows, distribution notices/source/redistribution review, signing/install/update/minimum-distro, and puzzle-runtime decisions remain open. Preserve the React/Tauri reference and original campaign data. No release claim is made.

## Third complete focused qualification (all 14 passed)

**Scope.** This update applies to the exact optimized stage in `/tmp/native-parity-release-candidate-retry/manager`, built from clean product source `30a5f0fbdbf93f87d32f9b1b8ab4ab1eb718bc75`. It appends a third focused run to the existing stage proof after commit `0f54d62`; it does not change the packaged binaries. The third run used clean verifier/docs source `dd1a0b9f050a014b81f2a4f40c90e4dfc697c218` (only verifier/documentation changes relative to product `30a5f0f`) and produced a complete aggregate exit 0 with all 14 case markers at 0. Its pair file is byte-identical in identity to the stage binaries: host `c7cec47cf8aeca5d929785a0040f19a00501970a7f68e2ac631fc25d063f24cb`; native `55bb710e5706337bcc012d8e3098138eeb3445991d1d6dcceaf39b5cb014f39c`. Pair-file SHA-256 `2cbf461c3f2c8afd3a58e7a7ec46304f302b14b89525a1b4b26d58abd12fcb72`; final run command hash `9e1612d67d7db5125d26bd7dc73102999a5e1a23d61b936efe2e61e0f9537314`.

### Preserve the previous aggregates

The two prior 14-case aggregates remain immutable and nonpassing:

1. Initial run `/tmp/native-parity-release-candidate-retry/qualification.exit`: exit 1, 13/14 passed. `gm-thumbnails` sampled transitional geometry at y=1543 and observed gray `(111,131,109)` rather than expected magenta `(220,80,150)`; the stable thumbnail bounds had not settled.
2. Corrected-verifier run `/tmp/native-parity-release-candidate-corrected-qualification/qualification.exit`: exit 1, 13/14 passed. Its separate lifecycle journey failed at the explicit-save-clean wait. The targeted lifecycle correction and later full rerun do not rewrite this aggregate.

A separate exact-pair thumbnail retest then passed: report SHA-256 `0375a76fa5cf9143c21ccbf2b5614c321a516d075ac86823a7aa2c840e3bdeb4`. It preserves the initial y=1543 gray sample with `stableBounds:false`, then reads the same thumbnail at y=1520 with expected magenta twice at stable bounds. It reports held raster equal, source data unchanged, ten scoped requests and 55 closed request/ACK pairs. This targeted retest is evidence alongside, not a substitution for, either aggregate.

### Third, complete focused run

Final run results are at `/tmp/native-parity-release-candidate-final-qualification/qualification`. The runner aggregate exit is `0`; each of the following 14 case exit files contains `0`. Report hashes identify each case's final report or wire evidence (the stage-verifier case has a log rather than a JSON report):

| Case | Bounded evidence scope | Evidence SHA-256 |
|---|---|---|
| `stage-verify` | Packaged CLI synthetic save/close/reopen; actual isolated-X11 packaged GUI startup/open and synthetic writer lock; sibling-host launch trace; ignored development-fixture control. | Log `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435`; startup screenshot `f5ab8ea029533cd2c77cc8d37697989d53c7ddfbc524903ed727445f6029a7c5` |
| `lifecycle` | Synthetic GM/Presenter lifecycle, save/reopen and held-output assertions. | Report `97d9a85b08dab565279da541fc0a252add5e6c3f2db9fc34c6faa66ab8c47d1c` |
| `quick-capture` | Session Quick Capture and local recovery; exact source preservation. | Report `cba8e1903fe5be7b0cb0fcdf15dad921eed32db03c64d31ed92e4c93e7f85e0c` |
| `directory-links` | Faction/Location public directory links, saved-only/revocation behavior, held frame and independent reopen. | Verification report `96606bf1b23ebd4243249a3d0079b3ea07c113c12d1b2ffba26bdc9db4e01611` |
| `rich-nested` | Actual X11/AT-SPI nested-column interaction, local Undo/Redo, one save and exact raw readback. | Report `7035954cd583131d8b4cf9dd60098aa07cf03dae291627cd7bd9710a307cca3c` |
| `private-column-range` | Same-column range operation, raw metadata/opaque sibling preservation, local history and saved readback. | Report `beeee37c307aa49e28e8fb469389d17b10ff225165e4225492afc4161c4123fd`; wire `44a8310d90de5e11ab4cf520c2b0718615b4de1813fd074f5b01c6643ff8670d` |
| `keyboard-split-retention` | Keyboard resizing, focus retention through worker updates, saved split state after reopen. | Wire `86a801c7b7b49418e856057355a7553a4e0fdac15dd2416a91c51b788d8c0ae9` |
| `beat-title` | Exact existing Session beat-title local recovery and separately saved detached copy, with source unchanged. | Report `0899f709fbc7fb028c6ff542860caca907717397997dbb6c6e6455bbcfd2afa4` |
| `h2-continuous` | Bounded root/recognized-column H2 edit, mark retention, local history and raw/reopen checks. | Report `45002a59b851bc6ba4df7664d9f64ea5453ecdf6fed9cd2c9234fab0994775b2` |
| `recovery` | Automatic recovery after abrupt synthetic exit and explicit detached restore, source unchanged. | Report `3a78562077e547fc9f4ee055e7b785a50fa8be8fdad92347e31d267ca665d9d8` |
| `spotlight` | Saved-note image spotlight, paused/staged presentation, Clear and restart checks. | Report `7f323fdbe503b0ed77764e452e01da498fdecdfa4ca4eb99eaa8fd34cb7ddf6b` |
| `large-aggregate` | Large synthetic package Open/Apply/Save and independent readback. | Report `95c0047614c4e2092505237eed6b06658f3d7b73220f803e95b7f597d1b92236` |
| `gm-thumbnails` | Ten scoped thumbnail requests, duplicate/scope checks, held frame and unchanged source. Stable y=1520 sample settles with expected magenta; replies were 49,915–50,467 bytes. | Report `6beaddc563c922aeb6c8f8227a4969a11b83deb3ec65da43cd04e5b732f2cd54` |
| `benchmark` | Synthetic 11-map/one-asset package; full/compact replies from independent host processes. | Report `372d5184b78fb1686edde03697ffeef75b586c793fb84ce65e0e7009cd292781` |

All these passes are scoped to the named synthetic journeys. The aggregate is a focused optimized-stage result, not the full GUI registry or product parity acceptance.

### Current benchmark observations

The final benchmark report above measures 11 maps and one asset. Full replies were 142,757,407 bytes (`campaign.open` and `campaign.inspect`) and 142,756,134 bytes (`map.list`); compact replies were 2,160 and 1,341 bytes respectively.

| Method | Full wire / parse | Compact wire / parse |
|---|---:|---:|
| `campaign.open` (one observation) | 730.11 ms / 488.21 ms | 122.28 ms / 0.08 ms |
| `campaign.inspect` (three-observation warm median) | 738.73 ms / 289.64 ms | 0.10 ms / 0.02 ms |
| `map.list` (three-observation warm median) | 561.04 ms / 249.98 ms | 0.04 ms / 0.01 ms |

These synthetic timings depend on host contention and cache state; they do not establish representative latency, FPS or memory budgets.

## Other qualification and release boundaries

The current full GUI registry is separately frozen from verifier/docs source `fa861d5`, over product `30a5f0f`, and has 105 nonfixture cases plus two development fixtures (107 total). At the latest status read it had advanced to 44/105 nonfixture observations: 42 original results passed and two failed (`draft-navigation`, `record-editor-view-positions`); case 45 (`note-images`) was active. Both failures have separate exact-pair corrected pass evidence: draft-navigation report `130523c65b58aeb92649a4a62f6538d0b0c60b07ce69519a67657243f0733eed`; record-editor positions wire `98701a1987f1ed7e7ac2473fdf02ae77ed334c83404273fdd2b5371dcc94ff71`, with measurements `84ec5f2f2992b87c889351f675142aee0a1c2bcab878fb9d8a51bc83ca7230a8`. Those separate passes do not change the frozen registry results. The later strict complete aggregate is 107/107 observed, 101 initial passes and six failures; both fixtures passed. All six failures have separate corrected exact-pair passes; see [the immutable full aggregate and dispositions](native-regression-dispositions.md#separately-frozen-fa861d5-latest-registry--completed-original-run-targeted-dispositions).

The exact 30a5f0f inventory remains 479 normalized target-filtered rows and byte-identical to the previous optimized inventory: 34 lack top-level notice candidates, 15 have MPL metadata, and one lacks declared license metadata. Normalized Cargo compiler identities are CLI 233 and native 330, with 98 shared /465 union matched to inventory rows; compiler records and build-script link requests are not a final linked/shipped-component list. The ELF and inventory evidence remains local review, not legal clearance or a generated notice bundle.

Owner backup-package compatibility, physical Linux monitor/projector, actual macOS/Apple Silicon, Windows, notices/source and redistribution review, signing/install/update/minimum-distro gates, and deferred puzzle runtime remain open. The stage is still labeled `local-staging-only`; this 14-case pass is not authorization to distribute or retire the React/Tauri reference or original campaign data.
