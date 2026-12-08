# Optimized Linux candidate: compiled inputs and notice/asset correlation

**Local engineering review only; redistribution is not cleared.** This is not an
SBOM, a complete linked/shipped dependency determination, a third-party
NOTICE bundle, a source offer, or legal advice. The candidate still stages
only the project LICENSE, README, two executables, manifest and checksums.
The separate build evidence is private local review material, not payload.

## Exact evidence and source identity

The actual local optimized stage and independent evidence capture are
`/tmp/final-linux-candidate-74a9de3/{manager,manager-evidence}`, built from
committed `74a9de3f55c6b07ae1727a6c0bab86d4678b0d1d` by `git-archive`
using locked offline release/default-off builds for
`x86_64-unknown-linux-gnu`, rustc/Cargo 1.100.1. Both SHA256SUMS files
were independently checked, including every member size/hash bound by
the stage and evidence indexes. The actual Cargo stream records the
specific approved binary, opt-level 3, empty workspace feature list,
and no alternative executable or development feature.

| Evidence | SHA-256 |
| --- | --- |
| Exact CLI `campaign` | `5696cecda5be861e9dce85641fbf63fc622bf1f0a0e0bae53d33bca6dcb68e2d` |
| Exact native GUI `campaign-native` | `a8bf43859828c41edf5ed77abb9e691740f83149414d76a00e4bd542b981cf9e` |
| Stage manifest | `68887c7cd49a05cfa0978bb9b0db8aeea1fd6b1788c5fffa5b4a5a9aca315147` |
| Stage SHA256SUMS | `91b56ddb30bb2def15df24997c6bbddb27e88aebf25fcf4cfb4f2a3c07c3b860` |
| Evidence index | `7df4128863531f8ee2b76dae606ac29c3d1933984ff6bc1045653a0a61a801aa` |
| Evidence SHA256SUMS | `ae8a3bebf775580f268b6c4f4f9d75e0bef606aff0bcc4a4e13c127683ec7d72` |
| Headless lock (exact committed bytes) | `424a017cba5edfb83c57b2f79d235c01af9414635799745e16ccc91d6b16877e` |
| Native lock (exact committed bytes) | `6d0c2d3a2b5b815920dc2fff1d14bdb61978d3935fb1700f476572f100934714` |
| Repeated final 479-package Linux inventory | `429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae` |

The inventory at `/tmp/campaign-linux-license-inventory-final-74a9de3.json`
is the exact previously documented candidate graph ([notice triage](linux-notice-triage.md)).
Each actual Cargo package ID was matched to its unique name/version/source
in the corresponding exact committed lock and inventory, including workspace
relative path identities and the exact locked Git commit. A version-only
Cargo fragment was resolved against its workspace directory or Git repo
basename plus the lock, not by title or name alone. No ambiguous, redacted
or unmatched package identity was observed.

## Actual compiled inputs, not a linked-component assertion

A compiler-artifact row is an actual unit recorded by Cargo, including its
target kind/crate types/features/profile/freshness and normalized filenames.
A build-script-executed row is a separately recorded event, not a new
compiled package. The host/target distinction below follows the actual
normalized output directories `target/release/` and
`target/x86_64-unknown-linux-gnu/release/`, respectively. All compiler
artifact rows were `fresh=false` (not merely reused target artifacts).

| Category | CLI | GUI |
| --- | ---: | ---: |
| Resolved inventory package identities | 240 | 340 |
| Actual compiler-artifact rows | 290 | 411 |
| Actual build-script-executed rows | 43 | 57 |
| Distinct compiled package identities | 236 | 333 |
| Distinct host-only compiled identities | 53 | 43 |
| Distinct target-only compiled identities | 139 | 221 |
| Distinct identities with both host and target units | 44 | 69 |
| Resolved-only (for this build, no compiler artifact) | 4 | 7 |

There were 99 shared compiled package identities, **470 distinct compiled
identities union of 479 resolved**, comprising 444 registry packages, 22 Git
packages and four local workspace packages. The nine resolved identities with
no compiler artifact in either build were errno 0.3.14, euclid 0.22.14,
fax 0.2.7, glow 0.17.0, khronos-egl 6.0.0, termcolor 1.4.1, tiff 0.11.3,
time-macros 0.2.32, zlib-rs 0.6.9. ICU properties data 2.4.0 was resolved
but not separately compiled for the CLI, and was compiled by the GUI.

Read-only SHA-256 of all **444** observed registry `.crate` cache archives
(60,416,423 bytes total) matched each unique committed lock checksum.
All 22 observed Git crates use the exact pinned Rune commit
`7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a`; the current cached checkout
reported that commit and no tracked differences. This is verification of
the present archived/locked sources and checkout identity, not a separate
byte-for-byte audit of every extracted compilation file or generated output.

The units include 42 host custom-build scripts, 19 host proc macros and
45 host lib units for the CLI, and 50 host custom-build scripts, 23 host
proc macros and 48 host lib units for the GUI. CLI target units were
181 lib, two lib/cdylib/staticlib and one binary; GUI target units were
289 libs and one binary. Host-only tools may generate shipped code/assets.
Target-library compilation does not prove which code survived final
optimization. There was no link-map/static-object/source-availability audit.

## Notice triage that remains applicable to the final candidate

All **34/34** previously missing local root notice candidates were compiled.
Three were host-only proc macros (aristo-macros, turso_macros,
turso_sdk_kit_macros); the remainder had target units, not proof of final
link inclusion. The existing [notice triage](linux-notice-triage.md) identifies
30 pinned upstream root candidates but not final package/component
applicability. Four unresolved wrapper/root notices remain target-compiled:

| Package/version | Actual observed roles | Unresolved |
| --- | --- | --- |
| genawaiter 0.99.1 | CLI target lib, opt3 | No local/pinned root candidate located in bounded prior search |
| genawaiter-macro 0.99.1 | CLI target lib, opt3 (not proc-macro target) | Same, declared legacy MIT/Apache-2.0 metadata only |
| pack1 1.1.0 | CLI target lib, opt3, bytemuck feature | No local/pinned root candidate located in bounded prior search |
| libwebp-sys 0.9.6 | CLI and GUI host build script plus target lib, opt3; default/neon/parallel/std | Wrapper MIT notice gap; vendored COPYING/PATENTS candidates independently found |

libwebp-sys requested static `sharpyuv` and `webpsys` during both builds.
Other nonempty linked-library requests: CLI simsimd static `simsimd`;
GUI blake3 static SSE/AVX assembly (host and target), psm static
`psm_s`, and x11-dl `dl`. These are build-script requests, not proof of
final static-object inclusion or license selection.

All **15/15** MPL-2.0-identified packages actually compiled as GUI target
libraries, opt3: opuscule 0.2.2, spellbook 0.4.2, and all thirteen
Symphonia 0.5.5 packages from the existing notice triage. Symphonia actual
features include AAC, AIFF, FLAC, ISO MP4, MKV, MP3, Ogg, PCM, Vorbis and
WAV; opuscule default/std and spellbook default/default-hasher.
The six publisher-reported dirty archive packages also all target-compiled:
codespan-reporting 0.13.1, data-url 0.3.2, http 1.5.0 (CLI),
percent-encoding 2.3.2, spellbook 0.4.2 and weezl 0.1.12.
An upstream commit pointer alone is not exact packaged source, especially
for spellbook. Review actual applicable MPL file/source terms and any
constituent notices (including opuscule LICENSE-XIPH and dictionary
material) and retain/verify the corresponding exact source archive and
modifications; distinct publisher provenance is not a compliance finding.

## Positively identified embedded assets

A bounded read-only byte comparison used pinned Rune Git blobs, not
filesystem names or merely enabled features: each original blob was
bounded to 10 MiB, and the exact staged GUI ELF was opened read-only and
searched for its complete byte sequence. A positive match establishes
those bytes are embedded, not an exhaustive asset inventory. The GUI's
actual `rune-text` unit has `embedded-fonts` enabled, and the pinned
`crates/rune-text/src/fonts/default_fonts.rs` declares these native fonts.

| Identical embedded font | Bytes | SHA-256 |
| --- | ---: | --- |
| Inter-Regular.ttf | 411640 | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| Inter-Medium.ttf | 417300 | `97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872` |
| Inter-SemiBold.ttf | 419744 | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |

Exact pinned [Inter-LICENSE.txt](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/crates/rune/assets/Inter-LICENSE.txt)
SHA-256 `262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a`
identifies SIL OFL 1.1 copyright (c) 2016 The Inter Project Authors.
This distinct actual embedded font needs its applicable notice/terms
review, regardless of Rune's package-level MIT declaration.

All **11** complete PNGs for the `pan_*` middle-click autoscroll cursor
set likewise appear byte-identically in the actual GUI ELF. The pinned
[THIRD_PARTY_NOTICES.md](https://github.com/anomalyco/rune/blob/7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a/THIRD_PARTY_NOTICES.md)
SHA-256 `7c3ebcc4e3302d57767608d9e55a95aca3ebb0461b3e20b5fabf6820d49e628b`
explicitly identifies these Linux/Windows cursor bitmaps as derived from
Chromium's cursor resources and contains their BSD-3-Clause attribution
and terms. Preserve/review that actual third-party candidate rather than
assuming Rune MIT alone covers all assets.

| Identical PNG under `crates/rune/src/input/cursor/` | SHA-256 |
| --- | --- |
| pan_east.png | `14ff49ec9518209ac9e900317dabc3d6a6ef5d234a35d8950e4d8c7358da65b1` |
| pan_middle.png | `3abd959c499eb3f0ff02b6089199aeaf27278a3b80545e57cff55b26243c5cf5` |
| pan_middle_horizontal.png | `f05945fd53a9beaeb68222fa7d49ebeb0b605b8c0295115f9cc2a51fdb06dc31` |
| pan_middle_vertical.png | `4fd61985ad7a70c280140489f53f90efe1a43d3a24467b124b3ed55f7f5b4f7b` |
| pan_north.png | `0d44cbdc9729e20c8799e555fcd85e0616046738448275a1aa19a064d5cd4c6a` |
| pan_north_east.png | `277a7aea822911d3e8d1c5c2091178da858bed958f1f0f794eac93d73aae6b20` |
| pan_north_west.png | `5d592b129e6dd0e87f82dac9dab4d165a927570aa640645aa9e5e9d373d266d8` |
| pan_south.png | `36b2d795421a5db4d651bd279ad93806cca8330cb4ec62f9a44c0c3576f231e9` |
| pan_south_east.png | `ae782e43d12af9796b981155e40fe8d6cb0935d482e0c36a900e9a79d9c8f276` |
| pan_south_west.png | `d082351b80ffcbab4299d67b02d8bbfe69db3701bb919af92993e54286476f25` |
| pan_west.png | `73d34e2d43191623ee9caa1b9073cb1c01b09d88456aa0af279f571cbb038d8e` |

Other checked exact bytes (IBM Plex Mono native/web font and six Inter
web subsets, seven Windows-only cursor images, KaTeX compressed font
pack, RaTeX compressed WASM, markdown broken-image RGBA) were not present
as complete raw blobs. That does not establish absence after transforms,
compression, derivation or optimization. Actual rune-kit features were
empty, not markdown/math; Rune audio-decode and hunspell were enabled.
Generated shader/assembly/code, transformed assets and any dictionary
or other constituent source remain separate review. Rune root LICENSE
candidate SHA-256
`b1fe69afe2f6fe0884efc8936dab69bbdf3a319b3828a965ee1304fbd6a60021`.

## Immediate ELF and system-runtime boundary

The exact non-executing readelf evidence reports both as little-endian
x86-64 ELF64 position-independent executables, with normalized interpreter
`system:/lib64/ld-linux-x86-64.so.2`. Both have precisely four immediate
DT_NEEDED entries: `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`,
`ld-linux-x86-64.so.2`; no reported RPATH or RUNPATH. Both contain
required GLIBC version IDs up to GLIBC_2.35 (strong) and a weak GLIBC_2.39
entry, with GCC_4.2.0 among the libgcc version IDs. This is not an
independently tested minimum supported OS. Build IDs:
CLI `15cac64bc372ac13e3a4d8b1d9b5d30f51098005`, GUI
`a01d98bea695d7e2632d69310593ecb226ab3c58`.

Current review host system package metadata was libc6 2.41-12+deb13u4
and libgcc-s1 14.2.0-19, with the four named files resolving under
`/usr/lib/x86_64-linux-gnu/`. None is shipped as a separate file in
this stage. This does not describe all libraries loaded later by the
graphics, X11/Wayland, font/dialog/portal, compression or other services;
qualified system-runtime and bundled-vs-system attribution obligations
remain separate. No unrelated process was observed or traced in this pass.

**Remaining gate:** exact applicable notice/source and asset redistribution
review, resolution of the four target-compiled wrapper/root notice gaps,
actual applicable MPL and third-party attribution/source obligations,
possible embedded/generated/native/toolchain content, and runtime
compatibility/qualification. The application owner selected Apache-2.0;
the exact six-file local stage does not resolve third-party compliance.
The optimized stage is not a public release.
