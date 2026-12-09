# Optimized Linux stage qualification: commit 30a5f0f

**Status: local engineering candidate only.** This evidence records one exact locked/offline optimized Linux stage and its 14 focused synthetic qualification journeys. The stage build passed, but the original 14-case aggregate exited 1 because the GM thumbnail verifier sampled a transitional frame. Thirteen case runs passed in that aggregate; a separate exact-binary thumbnail retest passed after observing settled geometry. That separate retest does not rewrite the original case or turn the original aggregate into 14/14. This is not full native parity, owner-data acceptance, physical-device or other-OS qualification, redistribution clearance, or release authorization. The package manifest says `local-staging-only`; build evidence says `local-review-only`.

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

The newest full GUI registry uses verifier/documentation source `fa861d5` and contains 105 nonfixture cases plus two development-fixture cases (107 total); it is running separately. No registry result is included in this stage proof. A fresh 14-case optimized qualification rerun uses the same exact staged binaries and clean verifier-only source `fd29cb0` with the settled-thumbnail correction, in `/tmp/native-parity-release-candidate-corrected-qualification`. The second aggregate completed with 13 passes, including the corrected thumbnail (report `ef5f58bcec410d3fd1b31298f595d593d84d9cf01fcab52b6592e518b62d523a`), and one lifecycle failure (explicit Save clean-state wait). That failure has a separate exact-pair full passing retest (report `7348de1c48b4d5cc81beb500f4475576201634161a2f2b4c44aff32df0417efa`) after a fresh elapsed/current Save admission, with all original privacy, held, saved-only and raw readback assertions retained; see [separate lifecycle disposition](native-regression-dispositions.md#separate-corrected-optimized-requalification-lifecycle-timing). Both original aggregates remain exit 1; neither is rewritten. Owner-supplied backup-package compatibility, physical Linux monitor/projector, actual macOS/Apple Silicon, Windows, distribution notices/source/redistribution review, signing/install/update/minimum-distro, and puzzle-runtime decisions remain open. Preserve the React/Tauri reference and original campaign data. No release claim is made.
