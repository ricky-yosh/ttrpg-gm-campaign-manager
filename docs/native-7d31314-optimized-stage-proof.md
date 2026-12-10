# 7d31314 optimized candidate — independent stage audit

**Approve the local optimized stage and packaged startup qualification only.** Independent evidence/source review, no rerun.

Exact frozen clean Git revision `7d31314963375aef26d3535471b6b148a8608882` matches source.commit and staged manifest. Git archive, Rust/Cargo 1.100.1, x86_64 Linux GNU, release, locked/offline, no default features and no declared feature additions. Build logs show separate optimized headless/native builds (5m50s/11m46s); compiler artifact records show exactly one executable each (`campaign` / `campaign-native`, features [], optLevel 3, debugAssertions false). Stage is exactly the six regular allowlisted files, 36,963,944-byte host and 70,717,680-byte GUI, Apache-2.0 license, no dev CLI/fixture/legacy or source campaign data. Independently verified stage and build-evidence SHA files, manifest file sizes/modes, lockfiles, license, executable identity and separate build evidence.

Evidence root `/tmp/native-parity-identity-candidate`.

| Evidence | SHA-256 |
|---|---|
| manager/campaign | `3cac43e65328164cf9783c02d667255ae2c66f51b80524637702b61c0d085b14` |
| manager/campaign-native | `d1edf754dfa8da1d1bd9513e98af203adb761794f0a5649687628263eb04b17e` |
| manager/manifest.json | `f4f72b0270d4483f08fbe3f231284df8a68936d2989fb6fb4b56e980f74531ad` |
| manager/SHA256SUMS | `1e699f8043563fb97e204c33f78be67d4f8ffa7294dcd6ac924aea35f2d2bea3` |
| build-evidence/evidence.json | `e5e0f5e2e7d41367461dcecaacb77e4bda887343cdbddc4842b3d5fee1fb8c2f` |
| build-evidence/SHA256SUMS | `29563dc8b585106c8effeaa838ae7fac4ab49bd54e4987f79ed71e2cc7d0148b` |
| stage.log | `1c11ac4b6ca9067ead37f076e11bcfbc7bc897b40e29f77fbd5a4ed1b65370fa` |
| schema.log | `866a22c847dbe32eeb4a3d304849476842bda3b21197d2ce19d9586ec8c442f7` |
| qualification.log | `8585fcde0904a155976a9d6dd8a0a4fb8fc63fc1f0423e8a7e35c9d275393435` |
| qualification/startup.png | `cc42f95169a0dfeff397938478bac8e85648dc20f2734630cfc7d6232f0fd3e7` |
| qualification/startup-execve.log | `352f9842d5fa2210a3219e0037a8bfe50e87969b2bae52a2ca7384dc1bb46c2d` |
| source/Cargo.lock | `9882f6a3227bf875ca0c0278cccdec8da20017793550f713c54a68e713efb94f` |
| source/apps/campaign-native/Cargo.lock | `0062f6b83d44782530eda944fe8a9b7f79c36d28882395583e6c923ed37ca36c` |
| source/LICENSE | `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4` |
| source/crates/campaign-cli/tests/verify_output_schemas.py | `da724b59f1c770c6516555109456edb03eee5010fb8a746c77e3aa7d456d33af` |
| source/scripts/verify-linux-native-stage.py | `dd2e4f7860eb33ead5ab313bd0279b0ec21a1426402c320585786317881d4b8b` |

Stage/schema/qualification exit markers all 0. Fresh packaged CLI synthetic save-close-reopen, exact isolated X11 package writer lock, reopened after owned shutdown with original synthetic names/stopped live, ignored development fixture, and one traced exact sibling `campaign serve` launch passed. The recorded SIGTERM is owned verifier teardown, not a normal GUI-close proof. Stage verified before/after, screenshot retained; startup log empty. No physical projector claim.

Schema consumer validated **397 successful replies against all 142 advertised Draft 2020-12 schemas**. Prior pinned stage logged 398 on the exact same schema verifier hash; no changes to CLI/core, lockfiles or verifier source occurred in this interval. The test requires exact complete EXPECTED catalog equality (schemas, methods, queries/mutations), validates input/output schema documents and each returned result with external retrieval disabled, and ends by asserting exactly all EXPECTED methods seen. The success-result counter increments per validated call, not per contract. Three async image-operation terminal waits call operation.status repeatedly while running/cancelRequested (10 ms sleep), so scheduling can naturally change total by one or more. This is the likely explanation; logs do not persist per-call counts, so exact prior/current poll difference is not independently reconstructable without additional instrumentation. All 142 schema contracts covered and passed on both runs; no reduced contract scope or assertion relaxation.

Build evidence is local compiled-input/ELF metadata only and not exact shipped dependency/embedded content inventory, notice bundle, legal or distribution clearance. The dedicated nonshipping replay/fixture builds and compact-loading benchmark subsequently completed, as detailed below. The current full frozen registry is separate and is not qualified by this stage audit. Do not carry older aggregate passes forward as current optimized candidate proof; no macOS, physical display, owner-copy validation or distribution qualification claimed.


## Final development-profile and loading evidence

All ten stage/build qualification markers now exit 0 (including separate schema,
qualification, replay/fixture Cargo, clean-package and final target clean,
binaries, benchmark and build-qualification markers). No retry or failed
reserve check in this run. Verified orchestration checksums, final frozen
source cleanliness, exact distinct native executable hashes and common host
hardlink identity; separate native inodes for release/replay/fixture. Guarded
locked/offline debug default-off then clean-package then explicit
`development-fixture` build recorded; final target directory removed and
both nonshipping binaries outside stage retained/hash-verified. Replay
3m48s and fixture 29.08s are build times, not runtime benchmarks.

| Nonshipping profile | Shared host SHA-256 | Native SHA-256 |
|---|---|---|
| Debug replay (default off, 200,347,040 bytes) | `3cac43e65328164cf9783c02d667255ae2c66f51b80524637702b61c0d085b14` | `4f58fbb36c1718e22cb7c88632c3842c8d43d98e8320b9c2a9246070da5b083a` |
| Development fixture (200,360,168 bytes) | same | `0d3ae695615de25b4b1c0e4600f0c6eb805b20ccfc9c0f9038e86dfe15625094` |

Exact release host benchmark independently audited:
`loading-benchmark/report.json` SHA
`113d169d213ac2e878a1fd8ac273fa66c3e0d7e3a652f76b35b6a9300f8d383a`;
benchmark script SHA `74b0ced85e43bd13e3be869434c0d384e42cf10377df7afb3125f32f4d6e2e77`.
All seven phase hash receipts match exact release host, raw observation medians
recomputed and confirmed. Eleven synthetic maps share one actual 9,724,823-byte
PNG, exact on-disk asset content SHA matches content-addressed filename
`600f452c33609cea797d5fcbe901386f43cb102d55a61e297dc0ae50f666cb75`;
independent reconstructed full data-URL SHA equals report
`7150ae0c8998a36043443113dc82b4416147cf08733d65ab3d4706995e47e7a1`.
Seed and both independent host opens assert exact campaign/map identity,
full URL equality when requested, exact compact summary shapes, on-demand
map.get full image, unchanged revision and no live presentation. Both hosts
read the same saved synthetic-only package in isolated temporary HOME/XDG/
LOCALAPPDATA with existing CAMPAIGN_ overrides removed. No owner data used.
Stopped/null presentation and compact record shape are verified here, not a
general Player permission/canary proof.

| Method | Full/compact bytes | Full/compact wire ms | Full/compact parse ms |
|---|---:|---:|---:|
| campaign.open | 142,757,382 / 2,135 | 944.92 / 72.87 | 258.17 / 0.07 |
| campaign.inspect | 142,757,382 / 2,135 | 501.52 / 0.06 | 259.95 / 0.02 |
| map.list | 142,756,134 / 1,341 | 504.67 / 0.04 | 284.41 / 0.01 |

Open one independent observation per mode, Inspect/map.list three warm
observations per mode (medians). Timing varies with host contention and
disk/page cache. This is excellent synthetic wire-size reduction and
observed latency evidence, not a supported-hardware sustained FPS,
memory budget or real-world owner-campaign qualification.
